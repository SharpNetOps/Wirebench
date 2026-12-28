use crate::{
    app::{App, Level, Modal},
    tools::{self, Field, Tool},
    ui,
};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
use ratatui::{Terminal, backend::TestBackend};
use std::path::PathBuf;

fn app() -> App {
    App::new(std::env::current_dir().unwrap())
}
fn press(app: &mut App, code: crossterm::event::KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}
fn render(app: &App, width: u16, height: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(width, height)).unwrap();
    t.draw(|f| ui::draw(f, app)).unwrap();
    t.backend()
        .buffer()
        .content
        .chunks(width as usize)
        .map(|row| row.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn compact_layout() {
    let mut app = app();
    let screen = render(&app, 80, 24);
    println!("{screen}");
    assert!(screen.contains("Serial monitor"));
    assert!(screen.contains("Build project"));
    assert!(render(&app, 50, 12).contains("Resize"));
    for tool in Tool::ALL {
        app.select(tool);
        press(&mut app, Char('?'));
        let help = render(&app, 64, 20);
        assert!(help.contains("Press any key"));
        assert!(help.contains(tool.spec().lesson.split_whitespace().next().unwrap()));
        press(&mut app, Esc);
    }
}

#[test]
fn typed_path_and_unicode_edits_are_isolated_from_shortcuts() {
    let mut a = app();
    press(&mut a, Char('4'));
    press(&mut a, Char('e'));
    a.paste("/dev/測試\n");
    press(&mut a, Left);
    press(&mut a, Backspace);
    press(&mut a, Char('q'));
    press(&mut a, Enter);
    assert_eq!(a.settings.port, "/dev/q試");
    assert!(!a.quit);
    press(&mut a, Down);
    press(&mut a, Enter);
    a.key(KeyEvent::new(Char('u'), KeyModifiers::CONTROL));
    a.paste("0");
    press(&mut a, Enter);
    assert_eq!(a.settings.baud, "115200");
    assert!(matches!(a.log.back(), Some((Level::Error, _))));
}

#[test]
fn cargo_filters_out_build_scripts() {
    assert_eq!(
        tools::artifact(
            r#"{"reason":"compiler-artifact","target":{"kind":["bin"]},"executable":"/tmp/path with spaces/fw"}"#
        ),
        Some(PathBuf::from("/tmp/path with spaces/fw"))
    );
    assert_eq!(
        tools::artifact(
            r#"{"reason":"compiler-artifact","target":{"kind":["custom-build"]},"executable":"build.rs"}"#
        ),
        None
    );
    assert_eq!(tools::artifact("not json"), None);
}

#[test]
fn cargo_uses_project_and_target_without_a_shell() {
    let mut a = app();
    a.settings.target = "riscv32imc-unknown-none-elf".into();
    let cmd = a.settings.build().unwrap();
    assert_eq!(cmd.get_current_dir(), Some(a.settings.project.as_path()));
    assert_eq!(
        cmd.get_args().collect::<Vec<_>>(),
        [
            "build",
            "--message-format=json-render-diagnostics",
            "--release",
            "--target",
            "riscv32imc-unknown-none-elf"
        ]
    );
    a.settings.elf = "previous".into();
    a.row = 2;
    press(&mut a, Enter);
    assert!(a.settings.elf.as_os_str().is_empty());
    assert!(!a.settings.release);
}

#[test]
fn invalid_elf_or_missing_port_never_starts_flash() {
    let mut a = app();
    a.select(Tool::Flash);
    press(&mut a, Char(' '));
    assert!(a.running.is_none());
    a.settings.port = "COM17".into();
    a.settings.elf = "Cargo.toml".into();
    press(&mut a, Char(' '));
    assert!(a.running.is_none());
    assert!(matches!(a.modal, Modal::Main));
    assert!(matches!(a.log.back(), Some((Level::Error, _))));
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn inspect_host_binary_and_block_flash() {
    let mut a = app();
    a.settings.elf = std::env::current_exe().unwrap();
    a.settings.port = "/dev/mock".into();
    let report = tools::inspect(&a.settings.elf).unwrap();
    assert!(report.lines.iter().any(|line| line.contains(".text")));
    assert!(!report.esp_candidate);
    let Err(error) = a.settings.esp(Tool::Flash) else {
        panic!("host executable passed flash validation")
    };
    assert!(error.contains("ELF64"));
    assert!(error.contains("X86_64"));
    assert!(error.contains(a.settings.elf.file_name().unwrap().to_str().unwrap()));
    let (info, _) = a.settings.esp(Tool::Info).unwrap();
    assert_eq!(
        info.get_args().collect::<Vec<_>>(),
        [
            "board-info",
            "--non-interactive",
            "--port",
            "/dev/mock",
            "--baud",
            "115200"
        ]
    );
}

#[test]
fn log_follows_or_holds_position_and_stays_bounded() {
    let mut a = app();
    for i in 0..1100 {
        a.log(Level::Output, i.to_string());
    }
    assert_eq!(a.log.len(), 1000);
    press(&mut a, PageUp);
    a.log(Level::Output, "next");
    assert_eq!(a.scroll, 6);
    press(&mut a, End);
    assert_eq!(a.scroll, 0);
}

#[test]
fn picker_finds_cargo_project() {
    let mut a = app();
    press(&mut a, Enter);
    assert!(matches!(&a.modal,Modal::Pick(p) if p.field==Field::Project));
    assert!(render(&a, 80, 24).contains("Select this Cargo project"));
    press(&mut a, Enter);
    assert!(matches!(a.modal, Modal::Main));
}

#[cfg(unix)]
#[test]
fn serial_monitor_round_trip_and_stop() {
    use crate::job::{Control, Event, Job, Task};
    use serialport::{SerialPort, TTYPort};
    use std::{
        io::{Read, Write},
        time::Duration,
    };
    let (mut master, slave) = TTYPort::pair().unwrap();
    let port = slave.name().unwrap();
    drop(slave);
    let timeout = Duration::from_secs(3);
    master.set_timeout(timeout).unwrap();
    let job = Job::start(Task::Monitor { port, baud: 115200 });
    let next = || job.events.recv_timeout(timeout).unwrap();
    assert!(matches!(next(), Event::Line(s) if s.starts_with("Connected")));
    master.write_all(b"sensor=42\r\n").unwrap();
    assert!(matches!(next(),Event::Line(s) if s=="sensor=42"));
    job.control.send(Control::Send("ping".into())).unwrap();
    let mut reply = [0; 5];
    master.read_exact(&mut reply).unwrap();
    assert_eq!(&reply, b"ping\n");
    assert!(matches!(next(),Event::Line(s) if s=="TX > ping"));
    job.control.send(Control::Stop).unwrap();
    assert!(matches!(next(), Event::Done(Ok(()))));
    job.shutdown();
}

#[test]
fn cargo_build_finds_lab_executable() {
    use std::time::{Duration, Instant};
    let mut a = App::new(std::env::current_dir().unwrap().join("labs/hello-elf"));
    press(&mut a, Char(' '));
    let deadline = Instant::now() + Duration::from_secs(30);
    while a.running.is_some() {
        assert!(Instant::now() < deadline, "Cargo timed out");
        a.tick();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(a.settings.elf.is_file());
    #[cfg(target_os = "linux")]
    {
        assert!(a.log.back().unwrap().1.contains("Inspect only"));
        press(&mut a, Char('2'));
        press(&mut a, Char(' '));
        let screen = render(&a, 120, 32);
        assert!(screen.contains("ELF SECTIONS"));
        assert!(screen.contains(".rodata"));
        assert!(screen.contains("█"));
    }
}

#[test]
fn riscv_elf_requires_explicit_review() {
    // Minimal ELF32 file with a single loadable segment.
    let mut elf = [0u8; 88];
    elf[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    for (offset, byte) in [
        (16, 2),
        (18, 243),
        (20, 1),
        (28, 52),
        (40, 52),
        (42, 32),
        (44, 1),
        (46, 40),
        (52, 1),
        (68, 88),
        (72, 88),
        (76, 5),
    ] {
        elf[offset] = byte;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "wirebench-{}-{nanos}-example.elf",
        std::process::id()
    ));
    let mut file = std::fs::File::create_new(&path).unwrap();
    std::io::Write::write_all(&mut file, &elf).unwrap();
    drop(file);
    let mut a = app();
    a.settings.elf = path.clone();
    a.settings.port = "COM17".into();
    a.select(Tool::Flash);
    press(&mut a, Char(' '));
    let cmd = a.settings.esp(Tool::Flash);

    let (cmd, _) = cmd.unwrap();
    assert_eq!(cmd.get_args().last(), Some(path.as_os_str()));
    assert!(matches!(a.modal, Modal::Flash(_)));
    assert!(a.running.is_none());
    let review = render(&a, 80, 24);
    assert!(review.contains("COM17"));
    assert!(review.contains("Riscv32"));
    // Mutate a byte in place (same file size and potentially identical mtime)
    // to confirm the content hash detects the swap.
    elf[80] = 0x42;
    std::fs::write(&path, elf).unwrap();
    press(&mut a, Char('y'));
    assert!(a.running.is_none());
    assert!(a.log.back().unwrap().1.contains("changed"));
    press(&mut a, Char(' '));
    std::fs::remove_file(&path).unwrap();
    press(&mut a, Esc);
    assert!(matches!(a.modal, Modal::Main));
    assert!(a.running.is_none());
}

#[cfg(unix)]
#[test]
fn denied_access_stops_all_serial_actions_without_starting_a_job() {
    use std::{fs, os::unix::fs::OpenOptionsExt};
    if nix::unistd::getuid().is_root() {
        return;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "wirebench-restricted-{}-{nanos}",
        std::process::id()
    ));
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o000)
        .open(&path)
        .unwrap();
    let mut a = app();
    a.settings.port = path.to_string_lossy().into_owned();
    for tool in [Tool::Flash, Tool::Monitor, Tool::Info] {
        a.select(tool);
        press(&mut a, Char(' '));
        assert!(a.running.is_none());
        assert!(matches!(&a.modal,Modal::PortAccess(r) if r.request.is_none()));
        let view = render(&a, 64, 20);
        assert!(view.contains("Permission denied"));
        assert!(view.contains("Esc  Back"));
        assert!(!view.contains("Request access"));
        press(&mut a, Esc);
        assert!(matches!(a.modal, Modal::Main));
        assert!(a.running.is_none());
    }
    drop(file);
    fs::remove_file(path).unwrap();
}

#[test]
fn requesting_help_never_opens_a_port() {
    let mut a = app();
    a.select(Tool::Monitor);
    a.settings.port = "COM17".to_owned();
    press(&mut a, Char('a'));
    assert!(matches!(&a.modal, Modal::PortAccess(r) if r.request.is_none()));
    let view = render(&a, 80, 24);
    assert!(view.contains("COM17"));
    assert!(view.contains("SERIAL PORT ACCESS"));
    assert!(a.running.is_none());
    press(&mut a, Esc);
    assert!(matches!(a.modal, Modal::Main));
}

#[cfg(unix)]
#[test]
fn finishing_an_access_request_never_retries_flash() {
    use std::{
        process::Command,
        time::{Duration, Instant},
    };
    for (program, success) in [("true", true), ("false", false)] {
        let mut a = app();
        a.select(Tool::Flash);
        a.settings.port = "/dev/null".into();
        a.modal = Modal::Authorizing;
        a.running = Some(crate::job::Job::start(crate::job::Task::Command(
            Command::new(program),
        )));
        let deadline = Instant::now() + Duration::from_secs(3);
        while a.running.is_some() {
            assert!(Instant::now() < deadline);
            a.tick();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(a.modal, Modal::Main));
        assert_eq!(matches!(a.log.back(), Some((Level::Success, _))), success);
        assert!(!a.log.iter().any(|(_, line)| line.contains("espflash")));
    }
}

#[test]
fn startup_selects_firmware_only_when_launched_from_source_root_without_arguments() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let demo = root.join("labs/esp32c3-test");
    let host = root.join("labs/hello-elf");
    assert_eq!(crate::startup_path(None, root.clone()), demo);
    assert_eq!(crate::startup_path(Some(host.clone()), root.clone()), host);
    assert_eq!(crate::startup_path(None, host.clone()), host);
    assert_eq!(crate::startup_path(Some(root.clone()), root.clone()), root);
    let explicit = PathBuf::from("firmware.elf");
    assert_eq!(crate::startup_path(Some(explicit.clone()), root), explicit);
}
