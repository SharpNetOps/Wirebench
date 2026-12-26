pub mod splash;

use crate::{
    app::{App, Level, Modal},
    tools::{Field, Tool},
};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const BG: Color = Color::Rgb(12, 17, 28);
const PANEL: Color = Color::Rgb(19, 27, 42);
const FOCUS: Color = Color::Rgb(28, 57, 71);
const BORDER: Color = Color::Rgb(54, 73, 94);
const TEXT: Color = Color::Rgb(224, 233, 246);
const MUTED: Color = Color::Rgb(147, 166, 191);
const MINT: Color = Color::Rgb(88, 230, 200);
const LILAC: Color = Color::Rgb(183, 160, 255);
const GOLD: Color = Color::Rgb(255, 201, 107);
const RED: Color = Color::Rgb(255, 133, 141);

fn panel(title: &str, color: Color) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BORDER))
        .bg(PANEL)
        .title(format!(" {title} ").fg(color).bold())
}

fn row(area: Rect, n: u16) -> Rect {
    Rect::new(area.x, area.y + n, area.width, 1)
}

fn inset(area: Rect) -> Rect {
    area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    })
}

fn tail(text: &str, width: u16) -> String {
    if text.width() <= width as usize {
        return text.into();
    }
    let mut left = width.saturating_sub(1) as usize;
    let mut start = text.len();
    for (i, c) in text.char_indices().rev() {
        let w = c.width().unwrap_or(0);
        if w > left {
            break;
        }
        left -= w;
        start = i;
    }
    format!("…{}", &text[start..])
}

pub fn fits(width: u16, height: u16) -> bool {
    width >= 64 && height >= 20
}

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    f.render_widget(Block::default().bg(BG).fg(TEXT), area);
    if !fits(area.width, area.height) {
        f.render_widget(
            Paragraph::new("Wirebench needs 64 × 20 cells. Resize the terminal.")
                .fg(GOLD)
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let top = if area.height >= 25 { 12 } else { 10 };
    let [header, workspace, log, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(top),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .areas(area);
    let status = if app.running.is_some() {
        let dots = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        format!(
            "{}  RUNNING  {:.1}s  ",
            dots[(app.started.elapsed().as_millis() / 100 % 10) as usize],
            app.started.elapsed().as_secs_f32()
        )
        .fg(GOLD)
    } else {
        "●  READY  ".fg(MINT)
    };
    f.render_widget(
        Line::from(vec![
            "  ◈  WIREBENCH ".fg(MINT).bold(),
            " /  Rust + ESP".fg(MUTED),
        ]),
        row(header, 0),
    );
    if area.width >= 85 {
        let port = if app.settings.port.is_empty() {
            "No port selected"
        } else {
            &app.settings.port
        };
        f.render_widget(
            Line::from(tail(port, area.width - 62).fg(MUTED)).centered(),
            row(header, 0),
        );
    }
    f.render_widget(Line::from(status).right_aligned(), row(header, 0));
    let [nav, form] = Layout::horizontal([
        Constraint::Length(if area.width >= 82 { 24 } else { 22 }),
        Constraint::Min(0),
    ])
    .areas(workspace);
    f.render_widget(panel("TOOLS", MUTED), nav);
    let inner = inset(nav);
    for (i, tool) in Tool::ALL.iter().enumerate() {
        let selected = *tool == app.tool;
        let line = Line::from(vec![
            format!(" {} ", i + 1).fg(if selected { BG } else { LILAC }),
            format!(" {}", tool.spec().name).into(),
        ]);
        let line = if selected {
            line.bg(MINT).fg(BG).bold()
        } else {
            line.fg(TEXT)
        };
        f.render_widget(
            Paragraph::new(line).bg(if selected { MINT } else { PANEL }),
            row(inner, i as u16 + 1),
        );
    }
    f.render_widget(" ?  Tool guide".fg(MUTED), row(inner, inner.height - 1));
    if area.width >= 110 {
        let [fields, notes] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(34)]).areas(form);
        draw_form(f, fields, app);
        draw_notes(f, notes, app);
    } else {
        draw_form(f, form, app);
    }
    draw_log(f, log, app);
    let shortcuts = if app.running.is_some() {
        if app.tool == Tool::Monitor {
            " Enter send   X stop   PgUp/Dn log   ? help"
        } else {
            " X cancel   PgUp/Dn log   ? help"
        }
    } else if area.width < 85 {
        " Tab tool  ↑↓ field  Enter select  Space run  E edit  Q quit"
    } else {
        " Tab tool    ↑↓ field    Enter select    E edit    Space run    P ports    Q quit"
    };
    f.render_widget(Paragraph::new(shortcuts).fg(MUTED).bg(PANEL), footer);
    draw_modal(f, area, app);
}

fn draw_notes(f: &mut Frame, area: Rect, app: &App) {
    let inner = inset(area);
    if app.tool == Tool::Inspect && !app.sections.is_empty() {
        f.render_widget(panel("ELF SECTIONS", LILAC), area);
        let max = app
            .sections
            .iter()
            .map(|(_, n)| *n)
            .max()
            .unwrap_or(1)
            .max(1);
        for (i, (name, n)) in app.sections.iter().enumerate() {
            let count = ((*n as u128 * 10).div_ceil(max as u128)) as usize;
            let color = [MINT, LILAC, GOLD, RED][i];
            f.render_widget(
                Line::from(vec![
                    format!("{name:<8}").fg(TEXT),
                    "█".repeat(count).fg(color),
                    "░".repeat(10 - count).fg(BORDER),
                    format!("{n:>11}").fg(TEXT),
                ]),
                row(inner, i as u16 + 1),
            );
        }
        f.render_widget(
            "Section sizes in bytes".fg(MUTED),
            row(inner, inner.height - 1),
        );
        return;
    }
    let field = app.fields()[app.row];
    let (heading, tip) = match field {
        Field::Project => (
            "Cargo.toml",
            "Pick the directory containing the manifest. Cargo also reads the project's .cargo/config.toml.",
        ),
        Field::Target => (
            "Target triple",
            "The target tells Rust which CPU and environment to compile for. Auto uses the project config or the host.",
        ),
        Field::Profile => (
            "Build profiles",
            "Use Debug for easier debugging. Release enables optimizations and usually produces smaller firmware.",
        ),
        Field::Elf => (
            "Executable file",
            "Rust often omits the .elf suffix. Select the executable in target/<triple>/release or use the latest build.",
        ),
        Field::Port => (
            "Serial interface",
            "Choose your USB device. Press A for port access help, or P then R to rescan connected boards.",
        ),
        Field::Baud => (
            "Line speed",
            "Match the monitor speed to the firmware. Flash and monitor speeds are configured separately.",
        ),
        Field::Send => (
            "UART transmit",
            "Type a message and press Enter. Wirebench appends a newline (LF).",
        ),
        Field::Action => match app.tool {
            Tool::Build => (
                "cargo build",
                "After a successful build, press 2 then Space to inspect the executable.",
            ),
            Tool::Inspect => (
                "Section sizes",
                "Compare code, constants, initialized data and zeroed memory in your ELF file.",
            ),
            Tool::Flash => (
                "espflash flash",
                "Confirm your board and port before writing. Leave the USB cable attached.",
            ),
            Tool::Info => (
                "espflash board-info",
                "Read chip details and flash capacity. The device may reset.",
            ),
            Tool::Monitor => (
                "UART · 8N1",
                "The monitor owns the port until you stop it with X.",
            ),
        },
    };
    f.render_widget(panel("FIELD GUIDE", LILAC), area);
    f.render_widget(heading.fg(LILAC).bold(), row(inner, 1));
    f.render_widget(
        Paragraph::new(tip).fg(TEXT).wrap(Wrap { trim: true }),
        Rect::new(inner.x, inner.y + 3, inner.width, inner.height - 3),
    );
}

fn draw_form(f: &mut Frame, area: Rect, app: &App) {
    let spec = app.tool.spec();
    let running = app.running.is_some();
    f.render_widget(panel(spec.name, MINT), area);
    let inner = inset(area);
    f.render_widget(spec.hint.fg(MUTED), row(inner, 0));
    let step = if inner.height >= 10 { 2 } else { 1 };
    for (i, &field) in app.fields().iter().enumerate() {
        let active = i == app.row;
        let target = row(inner, 2 + i as u16 * step);
        let arrow = if active { "› " } else { "  " };
        if field == Field::Action {
            let label = if running { "Stop" } else { spec.action };
            let button = format!(" {arrow}{label}  ");
            let color = if running { GOLD } else { MINT };
            f.render_widget(
                Line::from(vec![
                    if active {
                        button.bg(color).fg(BG).bold()
                    } else {
                        button.fg(color).bold()
                    },
                    "  SPACE".fg(MUTED),
                ]),
                target,
            );
        } else {
            let value = app.settings.value(app.tool, field);
            let placeholder = match field {
                Field::Project => "Choose directory",
                Field::Target => "Auto · Cargo config",
                Field::Port => "Choose port",
                Field::Elf => "Choose executable",
                Field::Send => "Enter to send text + LF",
                _ => "",
            };
            let text = if value.is_empty() {
                placeholder
            } else {
                &value
            };
            let line = Line::from(vec![
                format!("{arrow}{:<11}", field.name()).fg(if active { MINT } else { MUTED }),
                tail(text, inner.width - 14).fg(if value.is_empty() { MUTED } else { TEXT }),
            ]);
            f.render_widget(
                Paragraph::new(line).bg(if active { FOCUS } else { PANEL }),
                target,
            );
        }
    }
    let hint = if running {
        if app.tool == Tool::Monitor {
            format!(
                "{}  ·  {} baud  ·  8N1",
                app.settings.port, app.settings.baud
            )
        } else {
            "Working…  X to cancel".into()
        }
    } else {
        match app.fields()[app.row] {
            Field::Project => "Enter browse  ·  E type directory",
            Field::Target => "Enter edit  ·  Empty for auto",
            Field::Profile => "Enter toggle Debug / Release",
            Field::Port => "Enter scan  ·  E edit  ·  A access",
            Field::Elf => "Enter browse  ·  E type file path",
            Field::Baud => "Enter edit  ·  Default 115200",
            _ => "Enter to continue",
        }
        .into()
    };
    f.render_widget(hint.fg(LILAC), row(inner, inner.height - 1));
}

fn draw_log(f: &mut Frame, area: Rect, app: &App) {
    let title = if app.scroll == 0 {
        "OUTPUT  /  LIVE".into()
    } else {
        format!("OUTPUT  /  {} lines back", app.scroll)
    };
    let block =
        panel(&title, LILAC).title_bottom(" PgUp/Dn scroll  ·  End live  ·  L clear ".fg(MUTED));
    f.render_widget(block, area);
    let inner = inset(area);
    let mut lines = vec![];
    for (level, text) in app.log.iter().rev().skip(app.scroll) {
        let (prefix, color) = match level {
            Level::Info => ("› ", LILAC),
            Level::Success => ("✓ ", MINT),
            Level::Error => ("! ", RED),
            Level::Output => ("  ", TEXT),
        };
        let mut chunks = vec![];
        let mut start = 0;
        let mut width = 0;
        for (i, c) in text.char_indices() {
            let w = c.width().unwrap_or(0);
            if width + w > inner.width as usize - 2 {
                chunks.push(&text[start..i]);
                start = i;
                width = 0;
            }
            width += w;
        }
        chunks.push(&text[start..]);
        for (i, chunk) in chunks.into_iter().enumerate().rev() {
            lines.push(
                Line::from(vec![
                    if i == 0 { prefix } else { "  " }.into(),
                    chunk.into(),
                ])
                .fg(color),
            );
            if lines.len() == inner.height as usize {
                break;
            }
        }
        if lines.len() == inner.height as usize {
            break;
        }
    }
    lines.reverse();
    f.render_widget(Paragraph::new(lines), inner);
}

fn popup(f: &mut Frame, area: Rect, height: u16, title: &str, color: Color) -> Rect {
    let w = (area.width - 4).min(78);
    let h = height.min(area.height - 2);
    let rect = Rect::new((area.width - w) / 2, (area.height - h) / 2, w, h);
    f.render_widget(Clear, rect);
    f.render_widget(
        panel(title, color).border_style(Style::new().fg(color)),
        rect,
    );
    inset(rect)
}

fn draw_modal(f: &mut Frame, area: Rect, app: &App) {
    match &app.modal {
        Modal::Main => {}
        Modal::Help => {
            let spec = app.tool.spec();
            let inner = popup(f, area, 20, &format!("GUIDE  /  {}", spec.name), LILAC);
            f.render_widget(Paragraph::new(spec.lesson).wrap(Wrap { trim: true }), inner);
            let help = [
                "1–5 / Tab    Switch tools      ↑↓    Select field",
                "Enter        Open field        E     Type a value",
                "Space        Run tool          X     Stop task",
                "P / F        Ports / ELF       L     Clear log",
                "PgUp / Dn    Scroll output     End   Follow log",
                "Ctrl+U       Clear input       Q     Quit",
            ];
            for (i, line) in help.iter().enumerate() {
                f.render_widget(line.fg(MUTED), row(inner, inner.height - 8 + i as u16));
            }
            f.render_widget(
                "Press any key to return".fg(MINT),
                row(inner, inner.height - 1),
            );
        }
        Modal::Pick(p) => {
            let inner = popup(f, area, 22, p.field.name(), MINT);
            f.render_widget(tail(&p.title, inner.width).fg(LILAC), row(inner, 0));
            let count = inner.height as usize - 3;
            let start = p
                .index
                .saturating_sub(count / 2)
                .min(p.items.len().saturating_sub(count));
            if p.items.is_empty() {
                f.render_widget(
                    "No ports detected. Connect a device and press R.".fg(GOLD),
                    row(inner, 2),
                );
            }
            for (i, item) in p.items.iter().enumerate().skip(start).take(count) {
                let active = i == p.index;
                let label = format!(
                    "{} {}",
                    if active { "›" } else { " " },
                    if p.field == Field::Port {
                        // Keep the port name and access marker ahead of a long USB product name.
                        item.label.clone()
                    } else {
                        tail(&item.label, inner.width - 2)
                    }
                );
                let style = if active {
                    Style::new().bg(FOCUS).fg(MINT)
                } else {
                    Style::new().fg(TEXT)
                };
                f.render_widget(
                    Paragraph::new(label).style(style),
                    row(inner, 2 + (i - start) as u16),
                );
            }
            f.render_widget(
                "↑↓ move   Enter select   E type path   Esc back".fg(MUTED),
                row(inner, inner.height - 1),
            );
        }
        Modal::Edit(field, text, pos) => {
            let inner = popup(f, area, 6, field.name(), MINT);
            let left = tail(&text[..*pos], inner.width - 1);
            let x = left.width() as u16;
            f.render_widget(
                Paragraph::new(format!("{left}{}", &text[*pos..])).bg(FOCUS),
                row(inner, 1),
            );
            f.set_cursor_position((inner.x + x, inner.y + 1));
            f.render_widget(
                "Enter accept   Ctrl+U clear   Esc cancel".fg(MUTED),
                row(inner, 3),
            );
        }
        Modal::Flash(review) => {
            let inner = popup(f, area, 15, "CONFIRM FLASH", GOLD);
            f.render_widget(
                "This will overwrite firmware on the selected ESP.".fg(GOLD),
                row(inner, 0),
            );
            f.render_widget(review.summary.as_str().fg(LILAC), row(inner, 2));
            f.render_widget(
                format!(
                    "Port   {}  /  {} baud",
                    tail(&app.settings.port, inner.width - 26),
                    app.settings.flash_baud
                ),
                row(inner, 4),
            );
            let path = app.settings.elf.display().to_string();
            let width = inner.width - 7;
            let path = tail(&path, width * 3);
            f.render_widget("ELF".fg(MUTED), row(inner, 6));
            f.render_widget(
                Paragraph::new(path).wrap(Wrap { trim: false }),
                Rect::new(inner.x + 7, inner.y + 6, width, 3),
            );
            f.render_widget(
                "Verify the exact board and keep it connected.".fg(MUTED),
                row(inner, 10),
            );
            f.render_widget(
                "Y  Write firmware     Esc  Cancel".fg(MINT).bold(),
                row(inner, 12),
            );
        }
        Modal::PortAccess(review) => {
            let inner = popup(f, area, 15, "SERIAL PORT ACCESS", GOLD);
            f.render_widget(
                tail(&review.description, inner.width).fg(TEXT).bold(),
                row(inner, 0),
            );
            let denied = crate::access::denied(&app.settings.port);
            let status = if denied {
                "Permission denied. Read and write access required."
            } else {
                "Port access depends on OS permissions and availability."
            };
            f.render_widget(status.fg(GOLD), row(inner, 2));
            let (help, keys) = if review.request.is_some() {
                (
                    "Press A to ask Linux for temporary read and write access for your account on this port. Your system may ask for administrator approval. Access lasts until the device is disconnected. No permanent rule is installed.",
                    "A  Request access     P  Other port     Esc  Back",
                )
            } else {
                (crate::access::advice(), "P  Other port     Esc  Back")
            };
            f.render_widget(
                Paragraph::new(help).wrap(Wrap { trim: true }),
                Rect::new(inner.x, inner.y + 4, inner.width, 6),
            );
            f.render_widget(
                "Press Space to retry after resolving access.".fg(MUTED),
                row(inner, 10),
            );
            f.render_widget(keys.fg(MINT).bold(), row(inner, 12));
        }
        Modal::Authorizing => {
            let inner = popup(f, area, 7, "SYSTEM AUTHORIZATION", LILAC);
            f.render_widget("Check the system approval dialog.".fg(TEXT), row(inner, 0));
            f.render_widget(
                "Never enter a password in Wirebench.".fg(MUTED),
                row(inner, 2),
            );
            f.render_widget("Esc  Cancel request".fg(MINT), row(inner, 4));
        }
        Modal::Stop => {
            let inner = popup(f, area, 6, "STOP TASK?", GOLD);
            let warning = if app.tool == Tool::Flash {
                "An interrupted flash may leave the ESP unable to boot."
            } else {
                "Cancel the running command?"
            };
            f.render_widget(warning.fg(GOLD), row(inner, 0));
            f.render_widget("Y  Stop task     Esc  Continue".fg(MINT), row(inner, 2));
        }
    }
}
