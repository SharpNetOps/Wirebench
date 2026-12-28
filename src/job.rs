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
                    // Kill the full process tree so child rustc processes do not linger.
                    let _ = Command::new("taskkill")
                        .args(["/T", "/F", "/PID", &child.id().to_string()])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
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
            let line = String::from_utf8_lossy(&self.0).into_owned();
            let _ = output.send(Event::Line(line));
            self.0.clear();
        }
    }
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
