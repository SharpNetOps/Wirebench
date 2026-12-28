//! One worker at a time owns the port. Bounded output keeps noisy devices
//! from consuming unbounded memory when the terminal is slow.
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread::{self, JoinHandle},
    time::Duration,
};

pub enum Task {
    Command(Command),
    Monitor { port: String, baud: u32 },
}

pub enum Control {
    Stop,
    Send(String),
}

pub enum Event {
    Line(String),
    Artifact(std::path::PathBuf),
    Done(Result<(), String>),
}

pub struct Job {
    pub events: Receiver<Event>,
    pub control: SyncSender<Control>,
    worker: JoinHandle<()>,
}

impl Job {
    pub fn start(task: Task) -> Self {
        let (output, events) = mpsc::sync_channel(256);
        let (control, input) = mpsc::sync_channel(16);
        let worker = thread::spawn(move || {
            let result = match task {
                Task::Command(cmd) => run(cmd, &input, &output),
                Task::Monitor { port, baud } => monitor(port, baud, &input, &output),
            };
            let _ = output.send(Event::Done(result.map_err(|e| e.to_string())));
        });
        Self {
            events,
            control,
            worker,
        }
    }

    pub fn shutdown(self) {
        drop(self.control);
        drop(self.events);
        let _ = self.worker.join();
    }
}

fn run(mut cmd: Command, input: &Receiver<Control>, output: &SyncSender<Event>) -> io::Result<()> {
    let cargo = cmd.get_program() == "cargo";
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound && cargo {
                return io::Error::other("Cargo missing. Install Rust from rustup.rs, then reopen Wirebench to build projects.");
            }
            if e.kind() == io::ErrorKind::NotFound
                && std::path::Path::new(cmd.get_program()).file_stem()
                    == Some(std::ffi::OsStr::new("espflash"))
            {
                io::Error::other("espflash missing. Install with: cargo install espflash --locked")
            } else {
                io::Error::other(format!("{}: {e}", cmd.get_program().to_string_lossy()))
            }
        })?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    thread::scope(|s| {
        let out = s.spawn(|| {
            if !cargo {
                return pipe(stdout, output);
            }
            for line in BufReader::new(stdout).lines() {
                if let Some(path) = crate::tools::artifact(&line?) {
                    let _ = output.send(Event::Artifact(path));
                }
            }
            Ok::<_, io::Error>(())
        });
        let err = s.spawn(|| pipe(stderr, output));
        let status = wait(&mut child, input, cmd.get_program() == "/usr/bin/pkexec");
        out.join().unwrap()?;
        err.join().unwrap()?;
        status
    })
}

fn wait(child: &mut Child, input: &Receiver<Control>, authorizing: bool) -> io::Result<()> {
    loop {
        if let Some(status) = child.try_wait()? {
            if authorizing {
                match status.code() {
                    Some(126) => return Err(io::Error::other("Cancelled in the system dialog")),
                    Some(127) => {
                        return Err(io::Error::other(
                            "Authorization unavailable or denied. Check the desktop authentication agent",
                        ));
                    }
                    _ => {}
                }
            }
            return if status.success() {
                Ok(())
            } else {
                Err(io::Error::other(status.to_string()))
            };
        }
        match input.recv_timeout(Duration::from_millis(40)) {
            Err(mpsc::RecvTimeoutError::Timeout) | Ok(Control::Send(_)) => continue,
            _ => {
                #[cfg(unix)]
                {
                    use nix::{
                        sys::signal::{Signal, killpg},
                        unistd::Pid,
                    };
                    let _ = killpg(Pid::from_raw(child.id() as i32), Signal::SIGKILL);
                }
                #[cfg(windows)]
                {
                    // Resolve System32 explicitly so a rogue taskkill.exe in the
                    // working directory or app directory cannot be executed.
                    if let Some(root) = std::env::var_os("SystemRoot") {
                        let taskkill = std::path::PathBuf::from(root)
                            .join("System32")
                            .join("taskkill.exe");
                        if taskkill.is_file() {
                            let _ = Command::new(taskkill)
                                .args(["/T", "/F", "/PID", &child.id().to_string()])
                                .stdin(Stdio::null())
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .status();
                        }
                    }
                }
                let _ = child.kill();
                child.wait()?;
                return Err(io::Error::other("Cancelled"));
            }
        }
    }
}

#[derive(Default)]
struct Lines(Vec<u8>);

impl Lines {
    fn push(&mut self, bytes: &[u8], output: &SyncSender<Event>) {
        for &byte in bytes {
            match byte {
                b'\r' | b'\n' => self.flush(output),
                b'\t' => self.0.push(b' '),
                32..=255 => self.0.push(byte),
                _ => {}
            }
            if self.0.len() >= 4096 {
                self.flush(output);
            }
        }
    }
    fn flush(&mut self, output: &SyncSender<Event>) {
        if !self.0.is_empty() {
            let decoded = String::from_utf8_lossy(&self.0);
            let line = sanitize_line(&decoded);
            if !line.is_empty() {
                let _ = output.send(Event::Line(line));
            }
            self.0.clear();
        }
    }
}

/// Strip C0/C1 control characters and Unicode bidi override characters so
/// untrusted serial devices or build logs cannot spoof or hijack the terminal.
fn sanitize_line(text: &str) -> String {
    text.chars()
        .filter(|&c| {
            !c.is_control()
                && !matches!(
                    c,
                    '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'
                        ..='\u{202E}' | '\u{2066}'
                        ..='\u{2069}' | '\u{FEFF}'
                )
        })
        .collect()
}

fn pipe(mut reader: impl Read, output: &SyncSender<Event>) -> io::Result<()> {
    let mut lines = Lines::default();
    let mut buf = [0; 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            lines.flush(output);
            return Ok(());
        }
        lines.push(&buf[..n], output);
    }
}

fn monitor(
    port: String,
    baud: u32,
    input: &Receiver<Control>,
    output: &SyncSender<Event>,
) -> io::Result<()> {
    let mut serial = serialport::new(&port, baud)
        .timeout(Duration::from_millis(80))
        .open()
        .map_err(|err| io::Error::other(format!("{port}: {err}. {}", crate::access::advice())))?;
    let _ = output.send(Event::Line(format!("Connected to {port} at {baud} baud")));
    let mut lines = Lines::default();
    let mut buf = [0; 1024];
    loop {
        match input.try_recv() {
            Ok(Control::Stop) | Err(TryRecvError::Disconnected) => {
                lines.flush(output);
                return Ok(());
            }
            Ok(Control::Send(text)) => {
                writeln!(serial, "{text}")?;
                let _ = output.send(Event::Line(format!("TX > {text}")));
            }
            Err(TryRecvError::Empty) => {}
        }
        match serial.read(&mut buf) {
            Ok(0) => return Err(io::Error::other("Port disconnected")),
            Ok(n) => lines.push(&buf[..n], output),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => lines.flush(output),
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_strip_ansi_c1_and_bidi_controls_but_keep_unicode() {
        let (tx, rx) = mpsc::sync_channel(4);
        let mut lines = Lines::default();
        let raw = "ok \x1b[31mred\u{009b}32m \u{202e}spoof\u{2069} æøå\n";
        lines.push(raw.as_bytes(), &tx);
        assert_eq!(rx.recv().unwrap().into_line(), "ok [31mred32m spoof æøå");
    }

    impl Event {
        fn into_line(self) -> String {
            match self {
                Self::Line(s) => s,
                _ => panic!("expected Line event"),
            }
        }
    }
}
