use crate::{
    access,
    job::{Control, Event, Job, Task},
    picker::Picker,
    tools::{self, Field, Settings, Tool},
};
use crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};
use std::{collections::VecDeque, path::PathBuf, sync::mpsc::TryRecvError, time::Instant};

pub enum Modal {
    Main,
    Edit(Field, String, usize),
    Pick(Picker),
    Flash(tools::FlashReview),
    Stop,
    PortAccess(access::Review),
    Authorizing,
    Help,
}

#[derive(Clone, Copy)]
pub enum Level {
    Info,
    Success,
    Error,
    Output,
}

pub struct App {
    pub settings: Settings,
    pub tool: Tool,
    pub row: usize,
    pub modal: Modal,
    pub log: VecDeque<(Level, String)>,
    pub scroll: usize,
    pub sections: Vec<(&'static str, u64)>,
    pub running: Option<Job>,
    pub started: Instant,
    pub quit: bool,
    binaries: Vec<PathBuf>,
}

impl App {
    pub fn new(project: PathBuf) -> Self {
        let mut app = Self {
            settings: Settings::new(project),
            tool: Tool::Build,
            row: 0,
            modal: Modal::Main,
            log: VecDeque::new(),
            scroll: 0,
            sections: Vec::new(),
            running: None,
            started: Instant::now(),
            quit: false,
            binaries: vec![],
        };
        if app.settings.project.join("Cargo.toml").is_file() {
            app.log(
                Level::Info,
                format!("Build project  {}", app.settings.project.display()),
            );
        } else {
            app.log(
                Level::Info,
                "Choose a Cargo project or open an existing ELF with F.",
            );
        }
        app.log(
            Level::Info,
            "Press ? for the current tool's guide and shortcuts.",
        );
        app
    }

    pub fn log(&mut self, level: Level, message: impl Into<String>) {
        if self.log.len() == 1000 {
            self.log.pop_front();
        }
        if self.scroll > 0 {
            self.scroll = (self.scroll + 1).min(999);
        }
        self.log.push_back((level, message.into()));
    }

    pub fn fields(&self) -> &'static [Field] {
        if self.running.is_some() && self.tool == Tool::Monitor {
            &[Field::Send, Field::Action]
        } else {
            self.tool.spec().fields
        }
    }

    pub fn select(&mut self, tool: Tool) {
        self.tool = tool;
        self.row = 0;
    }

    pub fn tick(&mut self) -> bool {
        let mut changed = false;
        for _ in 0..256 {
            let Some(job) = &self.running else { break };
            let event = match job.events.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => Event::Done(Err("Worker disconnected".into())),
            };
            changed = true;
            match event {
                Event::Line(line) => self.log(Level::Output, line),
                Event::Artifact(file) => self.binaries.push(file),
                Event::Done(result) => {
                    self.running.take().unwrap().shutdown();
                    let authorizing = matches!(self.modal, Modal::Authorizing);
                    self.modal = Modal::Main;
                    self.row = 0;
                    if authorizing {
                        let port = &self.settings.port;
                        match result {
                            Ok(())
                                if std::path::Path::new(port).exists() && !access::denied(port) =>
                            {
                                self.log(
                                    Level::Success,
                                    format!(
                                        "Access granted to {port}. Press Space to retry manually."
                                    ),
                                )
                            }
                            Ok(()) => self.log(
                                Level::Error,
                                "Port still unavailable. Reconnect and choose the device with P.",
                            ),
                            Err(e) => self.log(
                                Level::Error,
                                format!(
                                    "Access request did not complete ({e}). {}",
                                    access::advice()
                                ),
                            ),
                        }
                        break;
                    }
                    match result {
                        Err(e) => self.log(Level::Error, e),
                        Ok(()) => {
                            self.log(
                                Level::Success,
                                format!(
                                    "{} finished in {:.1}s",
                                    self.tool.spec().name,
                                    self.started.elapsed().as_secs_f32()
                                ),
                            );
                            if self.tool == Tool::Build {
                                match self.binaries.len() {
                                    0 => self.log(
                                        Level::Info,
                                        "No binary produced. Is this a library project?",
                                    ),
                                    1 => {
                                        let file = self.binaries.pop().unwrap();
                                        self.select_elf(file);
                                    }
                                    _ => {
                                        self.modal = Modal::Pick(Picker::binaries(std::mem::take(
                                            &mut self.binaries,
                                        )))
                                    }
                                }
                            }
                        }
                    }
                    break;
                }
            }
        }
        changed
    }

    pub fn select_elf(&mut self, file: PathBuf) {
        self.settings.elf = file;
        self.sections.clear();
        self.log(
            Level::Info,
            format!("Selected {}", self.settings.elf.display()),
        );
        match tools::inspect(&self.settings.elf) {
            Ok(report) if report.esp_candidate => {
                self.log(
                    Level::Success,
                    format!("{}  /  2 Inspect  /  3 Flash ESP", report.review.summary),
                );
            }
            Ok(report) => {
                self.log(
                    Level::Info,
                    format!(
                        "{}  /  Inspect only. For ESP, build the board's firmware project.",
                        report.review.summary
                    ),
                );
            }
            Err(error) => self.log(Level::Error, error),
        }
    }

    fn run(&mut self, confirmed: Option<tools::FlashReview>) -> Result<(), String> {
        self.scroll = 0;
        if matches!(self.tool, Tool::Build | Tool::Inspect) {
            self.sections.clear();
        }
        let s = &self.settings;
        if matches!(self.tool, Tool::Flash | Tool::Info | Tool::Monitor) && access::denied(&s.port)
        {
            let review = access::Review::new(&s.port);
            self.log(
                Level::Error,
                format!(
                    "Permission denied for {}. Read and write access required.",
                    review.description
                ),
            );
            self.modal = Modal::PortAccess(review);
            return Ok(());
        }
        let task = match self.tool {
            Tool::Build => {
                let cmd = s.build()?;
                self.settings.elf.clear();
                self.binaries.clear();
                Task::Command(cmd)
            }
            Tool::Inspect => {
                let report = tools::inspect(&s.elf)?;
                self.log(Level::Info, s.elf.display().to_string());
                self.sections = report.sections;
                for line in report.lines {
                    self.log(Level::Output, line);
                }
                return Ok(());
            }
            Tool::Flash | Tool::Info => {
                let (cmd, review) = s.esp(self.tool)?;
                if let Some(review) = review {
                    match confirmed {
                        None => {
                            self.modal = Modal::Flash(review);
                            return Ok(());
                        }
                        Some(previous) if previous != review => {
                            return Err("The ELF file changed during review. Inspect it again before flashing.".into());
                        }
                        Some(_) => {}
                    }
                }
                Task::Command(cmd)
            }
            Tool::Monitor => Task::Monitor {
                port: s.port.clone(),
                baud: s.connection(self.tool)?,
            },
        };
        if let Task::Command(cmd) = &task {
            let args = cmd
                .get_args()
                .map(|arg| arg.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" ");
            self.log(
                Level::Info,
                format!("$ {} {args}", cmd.get_program().to_string_lossy()),
            );
        }
        self.running = Some(Job::start(task));
        self.started = Instant::now();
        self.row = 0;
        Ok(())
    }

    fn edit(&mut self, field: Field) {
        let text = self.settings.value(self.tool, field);
        self.modal = Modal::Edit(field, text.clone(), text.len());
    }

    fn save(&mut self, field: Field, value: String) -> Result<(), String> {
        if matches!(field, Field::Project | Field::Target | Field::Elf) {
            self.sections.clear();
        }
        let s = &mut self.settings;
        match field {
            Field::Project => {
                let path = PathBuf::from(value)
                    .canonicalize()
                    .map_err(|e| e.to_string())?;
                if !path.join("Cargo.toml").is_file() {
                    return Err("Missing Cargo.toml in this directory.".into());
                }
                s.project = path;
                s.elf.clear();
            }
            Field::Target => {
                s.target = value.trim().into();
                s.elf.clear();
            }
            Field::Elf => {
                let file = PathBuf::from(value)
                    .canonicalize()
                    .map_err(|e| e.to_string())?;
                self.select_elf(file);
            }
            Field::Port => s.port = value.trim().into(),
            Field::Baud => {
                if value.parse::<u32>().unwrap_or(0) == 0 {
                    return Err("Use a positive baud rate.".into());
                }
                if self.tool == Tool::Monitor {
                    s.baud = value;
                } else {
                    s.flash_baud = value;
                }
            }
            Field::Send => self
                .running
                .as_ref()
                .ok_or("Monitor closed")?
                .control
                .try_send(Control::Send(value))
                .map_err(|e| e.to_string())?,
            _ => {}
        }
        Ok(())
    }

    fn open(&mut self, field: Field) -> Result<(), String> {
        match field {
            Field::Project | Field::Elf => {
                let s = &self.settings;
                let path = if field == Field::Elf {
                    s.elf.parent().unwrap_or(&s.project)
                } else {
                    &s.project
                };
                self.modal = Modal::Pick(Picker::files(field, path)?);
            }
            Field::Port => self.modal = Modal::Pick(Picker::ports()?),
            Field::Profile => {
                self.sections.clear();
                self.settings.release = !self.settings.release;
                self.settings.elf.clear();
            }
            Field::Action => self.run(None)?,
            _ => self.edit(field),
        }
        Ok(())
    }

    pub fn paste(&mut self, pasted: &str) {
        if let Modal::Edit(_, text, cursor) = &mut self.modal {
            let clean: String = pasted
                .chars()
                .filter(|c| !c.is_control())
                .take(4096)
                .collect();
            text.insert_str(*cursor, &clean);
            *cursor += clean.len();
        }
    }

    fn stop(&mut self) -> Result<(), String> {
        if let Some(job) = &self.running {
            job.control
                .try_send(Control::Stop)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn key(&mut self, key: KeyEvent) {
        if let Err(e) = self.handle(key) {
            self.scroll = 0;
            self.log(Level::Error, e);
        }
    }

    fn handle(&mut self, key: KeyEvent) -> Result<(), String> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let code = if ctrl && key.code == Char('c') {
            Esc
        } else {
            key.code
        };
        match std::mem::replace(&mut self.modal, Modal::Main) {
            Modal::Help => {}
            Modal::PortAccess(review) => match code {
                Char('a' | 'A') if !ctrl => {
                    let Some(request) = review.request else {
                        return Ok(());
                    };
                    let cmd = request.command(&self.settings.port)?;
                    self.running = Some(Job::start(Task::Command(cmd)));
                    self.started = Instant::now();
                    self.modal = Modal::Authorizing;
                }
                Char('p' | 'P') => self.open(Field::Port)?,
                _ => {}
            },
            Modal::Authorizing => {
                self.modal = Modal::Authorizing;
                if code == Esc {
                    self.stop()?;
                }
            }
            Modal::Flash(review) => {
                if matches!(code, Char('y' | 'Y')) && !ctrl {
                    self.run(Some(review))?;
                }
            }
            Modal::Stop => {
                if matches!(code, Char('y' | 'Y')) && !ctrl {
                    self.stop()?;
                }
            }
            Modal::Edit(field, mut text, mut pos) => {
                let prev = text[..pos].char_indices().next_back().map_or(0, |(i, _)| i);
                let next = pos + text[pos..].chars().next().map_or(0, char::len_utf8);
                match code {
                    Esc => return Ok(()),
                    Enter => return self.save(field, text),
                    Home => pos = 0,
                    End => pos = text.len(),
                    Left => pos = prev,
                    Right => pos = next,
                    Backspace => {
                        text.replace_range(prev..pos, "");
                        pos = prev;
                    }
                    Delete => text.replace_range(pos..next, ""),
                    Char('u') if ctrl => {
                        text.clear();
                        pos = 0;
                    }
                    Char(c) if !ctrl && !c.is_control() => {
                        text.insert(pos, c);
                        pos += c.len_utf8();
                    }
                    _ => {}
                }
                self.modal = Modal::Edit(field, text, pos);
            }
            Modal::Pick(mut p) => {
                let last = p.items.len().saturating_sub(1);
                match code {
                    Esc => return Ok(()),
                    Char('e') => {
                        self.edit(p.field);
                        return Ok(());
                    }
                    Char('r') if p.field == Field::Port => return self.open(Field::Port),
                    Up | Char('k') => p.index = p.index.saturating_sub(1),
                    Down | Char('j') => p.index = (p.index + 1).min(last),
                    Home => p.index = 0,
                    End => p.index = last,
                    PageUp => p.index = p.index.saturating_sub(10),
                    PageDown => p.index = (p.index + 10).min(last),
                    Enter if !p.items.is_empty() => {
                        let item = &p.items[p.index];
                        if item.directory {
                            p = Picker::files(p.field, &item.value)?;
                        } else {
                            return self.save(
                                p.field,
                                item.value.to_str().ok_or("Path must be UTF-8")?.into(),
                            );
                        }
                    }
                    _ => {}
                }
                self.modal = Modal::Pick(p);
            }
            Modal::Main => {
                let field = self.fields()[self.row];
                match code {
                    Char('?') | F(1) => self.modal = Modal::Help,
                    PageUp => self.scroll = (self.scroll + 5).min(self.log.len().saturating_sub(1)),
                    PageDown => self.scroll = self.scroll.saturating_sub(5),
                    End => self.scroll = 0,
                    Char('l') => {
                        self.log.clear();
                        self.scroll = 0;
                    }
                    Down | Char('j') => self.row = (self.row + 1) % self.fields().len(),
                    Up | Char('k') => {
                        self.row = (self.row + self.fields().len() - 1) % self.fields().len()
                    }
                    Enter if field == Field::Send => self.edit(field),
                    Esc | Char('q' | 'x' | ' ') | Enter if self.running.is_some() => {
                        if self.tool == Tool::Monitor {
                            self.stop()?;
                        } else {
                            self.modal = Modal::Stop;
                        }
                    }
                    _ if self.running.is_some() => {}
                    Char('q') => self.quit = true,
                    Esc if ctrl => self.quit = true,
                    Char(c @ '1'..='9') => {
                        if let Some(&tool) = Tool::ALL.get(c as usize - '1' as usize) {
                            self.select(tool);
                        }
                    }
                    Tab | Right | BackTab | Left => {
                        let n = Tool::ALL.len();
                        let i = Tool::ALL.iter().position(|t| *t == self.tool).unwrap();
                        let step = if matches!(code, Tab | Right) {
                            1
                        } else {
                            n - 1
                        };
                        self.select(Tool::ALL[(i + step) % n]);
                    }
                    Char(' ') => self.run(None)?,
                    Enter => self.open(field)?,
                    Char('e') if !matches!(field, Field::Profile | Field::Action) => {
                        self.edit(field)
                    }
                    Char('a' | 'A')
                        if matches!(self.tool, Tool::Flash | Tool::Info | Tool::Monitor) =>
                    {
                        if self.settings.port.is_empty() {
                            self.open(Field::Port)?;
                        } else {
                            self.modal =
                                Modal::PortAccess(access::Review::new(&self.settings.port));
                        }
                    }
                    Char('p') => self.open(Field::Port)?,
                    Char('f') => {
                        if !matches!(self.tool, Tool::Flash | Tool::Inspect) {
                            self.select(Tool::Inspect);
                        }
                        self.open(Field::Elf)?;
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(job) = self.running.take() {
            job.shutdown();
        }
    }
}
