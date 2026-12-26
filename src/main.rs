mod access;
mod app;
mod job;
mod picker;
mod tools;
mod ui;

use app::App;
use crossterm::{
    event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind},
    execute,
};
use std::{
    env,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

// From the source checkout, the top-level Cargo.toml builds Wirebench itself.
// An explicit directory or file always takes precedence over the bundled lab.
fn startup_path(argument: Option<PathBuf>, cwd: PathBuf) -> PathBuf {
    if let Some(path) = argument {
        return path;
    }
    let example = cwd.join("labs/esp32c3-test");
    if cwd.join("labs/hello-elf/Cargo.toml").is_file() && example.join("Cargo.toml").is_file() {
        example
    } else {
        cwd
    }
}

// A portable release includes a prebuilt ELF and the matching Cargo project.
// Prefer a user's own Cargo project when launched from its working directory.
fn bundled_demo(dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let project = dir.join("labs/esp32c3-test");
    let elf = dir.join("firmware/sharpnetops-esp32c3.elf");
    (project.join("Cargo.toml").is_file() && elf.is_file()).then_some((project, elf))
}

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let arg = args.next().map(PathBuf::from);
    if arg.as_deref() == Some(Path::new("--version")) || arg.as_deref() == Some(Path::new("-V")) {
        println!("wirebench {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if arg.as_deref() == Some(Path::new("--help")) || arg.as_deref() == Some(Path::new("-h")) {
        println!(
            "wirebench [PROJECT_DIRECTORY | ELF_FILE]\nwirebench --version\n\nPass a project folder to build it, or an ELF to inspect it.\nThe portable bundle includes an ESP32-C3 demo. Press ? inside for help."
        );
        return Ok(());
    }
    let cwd = env::current_dir()?;
    let demo = if arg.is_none() && !cwd.join("Cargo.toml").is_file() {
        env::current_exe()
            .ok()
            .and_then(|exe| bundled_demo(exe.parent()?))
    } else {
        None
    };
    let path = startup_path(arg, cwd);
    if args.next().is_some() || !path.exists() {
        return Err(io::Error::other(
            "Expected one existing project directory or ELF file.",
        ));
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("Wirebench needs an interactive terminal."));
    }
    let path = path.canonicalize()?;
    let mut app = if let Some((project, elf)) = demo {
        let mut app = App::new(project);
        app.select_elf(elf);
        app.select(tools::Tool::Inspect);
        app
    } else if path.is_file() {
        let mut app = App::new(env::current_dir()?);
        app.select_elf(path);
        app.select(tools::Tool::Inspect);
        app
    } else {
        App::new(path)
    };
    ratatui::run(|terminal| {
        execute!(io::stdout(), EnableBracketedPaste)?;
        let result = (|| -> io::Result<()> {
            let start = Instant::now();
            while start.elapsed() < ui::splash::DURATION {
                terminal.draw(|frame| ui::splash::draw(frame, start.elapsed()))?;
                if event::poll(Duration::from_millis(33))?
                    && let Event::Key(key) = event::read()?
                    && key.kind == KeyEventKind::Press
                {
                    if key.code == event::KeyCode::Char('q')
                        || (key.code == event::KeyCode::Char('c')
                            && key.modifiers.contains(event::KeyModifiers::CONTROL))
                    {
                        return Ok(());
                    }
                    break;
                }
            }
            let mut dirty = true;
            let mut fits = false;
            while !app.quit {
                if app.tick() || dirty || app.running.is_some() {
                    terminal.draw(|frame| {
                        fits = ui::fits(frame.area().width, frame.area().height);
                        ui::draw(frame, &app);
                    })?;
                }
                dirty = event::poll(Duration::from_millis(if app.running.is_some() {
                    50
                } else {
                    500
                }))?;
                if dirty {
                    match event::read()? {
                        Event::Key(k) if k.kind == KeyEventKind::Press && fits => app.key(k),
                        Event::Key(k)
                            if !fits
                                && k.code == event::KeyCode::Char('q')
                                && app.running.is_none() =>
                        {
                            app.quit = true
                        }
                        Event::Paste(text) if fits => app.paste(&text),
                        _ => {}
                    }
                }
            }
            Ok(())
        })();
        execute!(io::stdout(), DisableBracketedPaste)?;
        result
    })
}

#[cfg(test)]
mod tests;
