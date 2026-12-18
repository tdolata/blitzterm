//! Startup splash: the program emblem centred on the map table while campaigns and artwork load.

use super::menu::pal;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

/// Emblem size in terminal cells (half-block pixels are square: 1 column × 2 rows per cell).
const EMBLEM_COLS: u16 = 26;
const EMBLEM_ROWS: u16 = 12;

/// Draws the splash: emblem, wordmark and one hex per campaign that fills in as its artwork loads.
/// `total == 0` means the campaign list itself is still being read.
pub fn draw_splash(frame: &mut Frame, loaded: usize, total: usize) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(pal::TABLE)), area);

    // On tiny terminals skip the emblem and show just the wordmark and progress.
    let show_emblem = area.height >= EMBLEM_ROWS + 4 && area.width >= EMBLEM_COLS;
    let block_h = if show_emblem { EMBLEM_ROWS + 4 } else { 3 };
    let top = area.y + area.height.saturating_sub(block_h) / 2;
    if show_emblem {
        let emblem_area = Rect {
            x: area.x + (area.width - EMBLEM_COLS) / 2,
            y: top,
            width: EMBLEM_COLS,
            height: EMBLEM_ROWS,
        };
        frame.render_widget(Paragraph::new(emblem_lines(EMBLEM_COLS, EMBLEM_ROWS)), emblem_area);
    }

    let mut progress: Vec<Span> = Vec::new();
    if total == 0 {
        progress.push(Span::styled("Wczytywanie kampanii", Style::default().fg(pal::FADED)));
    } else {
        for i in 0..total {
            if i > 0 {
                progress.push(Span::raw(" "));
            }
            let (glyph, col) = if i < loaded { ("⬢ ", pal::BRASS) } else { ("⬡ ", pal::RULE) };
            progress.push(Span::styled(glyph, Style::default().fg(col)));
        }
    }
    let text = vec![
        Line::from(Span::styled(
            "BlitzTerm",
            Style::default().fg(pal::PAPER).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(progress),
    ];
    let text_y = if show_emblem { top + EMBLEM_ROWS + 1 } else { top };
    let text_area = Rect {
        x: area.x,
        y: text_y,
        width: area.width,
        height: 3.min(area.bottom().saturating_sub(text_y)),
    };
    frame.render_widget(Paragraph::new(text).alignment(Alignment::Center), text_area);
}

fn emblem_lines(cols: u16, rows: u16) -> Vec<Line<'static>> {
    let img = crate::gfx::render_emblem(cols as u32, rows as u32 * 2);
    let px = |x: u32, y: u32| -> Color {
        let p = img.get_pixel(x, y);
        if p[3] == 0 {
            pal::TABLE
        } else {
            Color::Rgb(p[0], p[1], p[2])
        }
    };
    (0..rows as u32)
        .map(|row| {
            Line::from(
                (0..cols as u32)
                    .map(|x| Span::styled("▀", Style::default().fg(px(x, row * 2)).bg(px(x, row * 2 + 1))))
                    .collect::<Vec<_>>(),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn splash_renders_at_any_size() {
        for (w, h) in [(10, 4), (40, 12), (80, 24), (200, 60)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            for (done, all) in [(0, 0), (3, 12), (12, 12)] {
                term.draw(|f| draw_splash(f, done, all)).unwrap();
            }
        }
    }

    /// Saves the splash as PNG (cell = 8×16 px; glyphs as small blocks):
    /// `BLITZ_PREVIEW_DIR=/tmp/x cargo test splash_png -- --ignored`.
    #[test]
    #[ignore]
    fn splash_png() {
        let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
        let (w, h) = (100u16, 30u16);
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| draw_splash(f, 5, 12)).unwrap();
        let buf = term.backend().buffer().clone();
        let rgb = |c: Color| match c {
            Color::Rgb(r, g, b) => image::Rgba([r, g, b, 255]),
            _ => image::Rgba([0, 0, 0, 255]),
        };
        let mut img = image::RgbaImage::new(w as u32 * 8, h as u32 * 16);
        for y in 0..h {
            for x in 0..w {
                let cell = &buf[(x, y)];
                let (fg, bg, sym) = (rgb(cell.fg), rgb(cell.bg), cell.symbol());
                for py in 0..16 {
                    for px in 0..8 {
                        let c = if sym == "▀" {
                            if py < 8 { fg } else { bg }
                        } else if !sym.trim().is_empty() && (3..13).contains(&py) && (1..7).contains(&px) {
                            fg
                        } else {
                            bg
                        };
                        img.put_pixel(x as u32 * 8 + px, y as u32 * 16 + py, c);
                    }
                }
            }
        }
        img.save(format!("{}/splash.png", dir)).unwrap();
    }
}
