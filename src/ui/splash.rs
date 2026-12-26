use super::*;
use std::time::Duration;

const LOGO: [&str; 8] = [
    " #### #                      #   #       #####",
    "#     #                      ##  #         #",
    "#     # ##   ###  # ## ####  ##  #  ###    #    ###  ####   ###",
    " ###  ##  #     # ##   #   # # # # #   #   #   #   # #   # #",
    "    # #   #  #### #    #   # #  ## #####   #   #   # #   #  ##",
    "    # #   # #   # #    ####  #  ## #       #   #   # ####     #",
    "####  #   #  #### #    #     #   #  ####   #    ###  #     ###",
    "                       #                             #",
];

pub const DURATION: Duration = Duration::from_millis(1900);
const WIDTH: u16 = 63;

pub fn draw(f: &mut Frame, elapsed: Duration) {
    let area = f.area();
    f.render_widget(Block::default().bg(BG), area);
    if area.width < WIDTH || area.height < 15 {
        f.render_widget(
            Line::from("SharpNeTops".fg(MINT).bold()).centered(),
            row(area, area.height / 2),
        );
        return;
    }

    let ms = elapsed.as_millis() as i32;
    // Extra tracking on wider terminals keeps neighbouring letters distinct.
    let starts = [6, 12, 18, 23, 29, 35, 41, 47, 53, 59];
    let gap = ((area.width - WIDTH) / starts.len() as u16).min(2);
    let width = WIDTH + gap * starts.len() as u16;
    let x = area.x + (area.width - width) / 2;
    let y = area.y + (area.height - 15) / 2;
    // The bright edge travels diagonally across the lettering. A second
    // pass picks out the settled logo before the workbench opens.
    for (r, line) in LOGO.iter().enumerate() {
        for (c, byte) in line.bytes().enumerate() {
            if byte == b' ' {
                continue;
            }
            let age = ms - c as i32 * 12 - r as i32 * 14;
            let color = match c {
                0..=27 => MINT,
                28..=39 => TEXT,
                _ => LILAC,
            };
            let (glyph, ink) = match age {
                ..0 => continue,
                0..45 => ('.', MUTED),
                45..90 => ('+', MINT),
                90..165 => ('#', Color::White),
                _ if (ms - 1070 - c as i32 * 7).abs() < 36 => ('#', Color::White),
                _ => ('#', color),
            };
            let offset = gap * starts.partition_point(|&start| start <= c) as u16;
            f.buffer_mut()[(x + c as u16 + offset, y + 2 + r as u16)]
                .set_char(glyph)
                .set_style(Style::new().fg(ink).bold());
        }
    }

    let label = Line::from(vec![
        "[ ".fg(MUTED),
        "SharpNeTops".fg(TEXT).bold(),
        " ]".fg(MUTED),
    ]);
    f.render_widget(label.centered(), row(area, y + 11));
    for n in 0..22u16 {
        let age = ms - i32::from(n) * 36;
        if age < 0 {
            break;
        }
        let (glyph, color) = if age < 80 {
            ('>', TEXT)
        } else if n == 21 {
            ('o', MINT)
        } else {
            ('-', BORDER)
        };
        let center = x + width / 2;
        f.buffer_mut()[(center + 10 + n, y + 11)]
            .set_char(glyph)
            .set_fg(color);
        f.buffer_mut()[(center - 10 - n, y + 11)]
            .set_char(if glyph == '>' { '<' } else { glyph })
            .set_fg(color);
    }
    f.render_widget(
        Line::from("Press any key to skip".fg(MUTED)).centered(),
        row(area, y + 14),
    );

    let remaining = DURATION.saturating_sub(elapsed).as_millis() as u16;
    if remaining < 250 {
        let Color::Rgb(br, bg, bb) = BG else { return };
        let fade = |a: u8, b: u8| {
            ((u16::from(a) * remaining + u16::from(b) * (250 - remaining)) / 250) as u8
        };
        for cell in &mut f.buffer_mut().content {
            if let Color::Rgb(r, g, b) = cell.fg {
                cell.set_fg(Color::Rgb(fade(r, br), fade(g, bg), fade(b, bb)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn frame(width: u16, height: u16, ms: u64) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|f| draw(f, Duration::from_millis(ms)))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .chunks(width as usize)
            .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn reveal_preserves_ascii_and_spelling() {
        let first = frame(80, 24, 0);
        let middle = frame(80, 24, 450);
        let complete = frame(80, 24, 1600);

        assert!(complete.is_ascii());
        assert!(complete.contains("SharpNeTops"));
        assert!(!first.contains('#'));
        assert!(middle.contains('#') && middle.contains('+'));
        assert_eq!(
            complete.matches('#').count(),
            LOGO.iter().map(|l| l.matches('#').count()).sum::<usize>()
        );
        assert_eq!(LOGO.iter().map(|l| l.len()).max(), Some(WIDTH as usize));
    }

    #[test]
    fn resizing_during_intro() {
        for (w, h) in [
            (1, 1),
            (32, 8),
            (63, 15),
            (64, 20),
            (73, 15),
            (83, 15),
            (120, 32),
        ] {
            let screen = frame(w, h, 1800);
            if w > 11 {
                assert!(screen.contains("SharpNeTops"));
            }
        }
    }
}
