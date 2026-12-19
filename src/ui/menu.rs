use super::*;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Palette of the "staff map table" look shared by the Main Menu and Campaign HQ:
/// a slate map-table background, map-paper text, and the classic staff-officer grease
/// pencils — blue for own forces / selection, red for shortages and warnings — plus brass
/// reserved strictly for prestige and veteran stars.
pub(super) mod pal {
    use ratatui::style::Color;
    pub const TABLE: Color = Color::Rgb(0x17, 0x20, 0x1D);
    pub const ROW_SEL: Color = Color::Rgb(0x22, 0x2E, 0x2A);
    pub const PAPER: Color = Color::Rgb(0xDA, 0xD3, 0xC0);
    pub const FADED: Color = Color::Rgb(0x8C, 0x94, 0x8A);
    pub const RULE: Color = Color::Rgb(0x3A, 0x4A, 0x43);
    pub const BLUE: Color = Color::Rgb(0x79, 0xA6, 0xCF);
    pub const RED: Color = Color::Rgb(0xCC, 0x6B, 0x5E);
    pub const BRASS: Color = Color::Rgb(0xC9, 0xA6, 0x4E);
    /// Raised sheets (popups, the briefing order) — a step lighter than the table.
    pub const SHEET: Color = Color::Rgb(0x23, 0x2D, 0x29);
    pub const SHEET_SEL: Color = Color::Rgb(0x2E, 0x3A, 0x35);
    /// Bevel: light catches the top/left edges, the bottom/right edges fall into shade.
    pub const BEVEL_LIGHT: Color = Color::Rgb(0x52, 0x63, 0x5B);
    pub const BEVEL_DARK: Color = Color::Rgb(0x0C, 0x12, 0x0F);
    pub const SHADOW: Color = Color::Rgb(0x0A, 0x0E, 0x0C);
}

/// Scales an RGB colour's brightness (`f < 1` darkens, `f > 1` lightens).
pub(super) fn shade(c: Color, f: f32) -> Color {
    match c {
        Color::Rgb(r, g, b) => {
            let m = |v: u8| (v as f32 * f).round().clamp(0.0, 255.0) as u8;
            Color::Rgb(m(r), m(g), m(b))
        }
        other => other,
    }
}

fn is_box_glyph(sym: &str) -> bool {
    matches!(sym, "─" | "│" | "┌" | "┐" | "└" | "┘" | "├" | "┤" | "┬" | "┴" | "┼")
}

/// Leaves one column on the right and one row below free for a raised sheet's shadow.
pub(super) fn sheet_rect(r: Rect) -> Rect {
    Rect { width: r.width.saturating_sub(1), height: r.height.saturating_sub(1), ..r }
}

/// Gives a bordered panel a raised, bevelled look: border glyphs on the top and left edges are lit,
/// those on the bottom and right edges are shaded (text in the title is left untouched).
pub(super) fn bevel(buf: &mut Buffer, area: Rect) {
    if area.width < 2 || area.height < 2 {
        return;
    }
    let bounds = buf.area;
    for y in area.top()..area.bottom().min(bounds.bottom()) {
        for x in area.left()..area.right().min(bounds.right()) {
            let on_edge = y == area.top() || x == area.left() || y == area.bottom() - 1 || x == area.right() - 1;
            if !on_edge {
                continue;
            }
            let cell = &mut buf[(x, y)];
            if !is_box_glyph(cell.symbol()) {
                continue;
            }
            // Corners shared by both edges: top-right is lit (light from the top), bottom-left shaded.
            let lit = y == area.top() || (x == area.left() && y != area.bottom() - 1);
            let fg = cell.fg;
            cell.set_fg(if lit { shade(fg, 1.2) } else { shade(fg, 0.55) });
        }
    }
}

pub(super) fn st(fg: Color) -> Style {
    Style::default().fg(fg)
}

pub(super) fn bold(fg: Color) -> Style {
    Style::default().fg(fg).add_modifier(Modifier::BOLD)
}

/// Thin plain-ruled panel on the map table with a quiet sentence-case title.
pub(super) fn panel(title: &str, active: bool) -> Block<'static> {
    Block::default()
        .title(Span::styled(
            format!(" {} ", title),
            if active { bold(pal::PAPER) } else { st(pal::FADED) },
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(st(if active { pal::BLUE } else { pal::RULE }))
        .style(Style::default().bg(pal::TABLE))
}

/// Width of `s` in terminal columns (what the terminal and ratatui use), not in characters:
/// some symbols, such as ⚓ or most emoji, take two columns.
pub(super) fn cols(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

fn char_cols(c: char) -> usize {
    UnicodeWidthChar::width(c).unwrap_or(0)
}

/// Truncates (with an ellipsis) or right-pads `s` to exactly `w` terminal columns.
pub(super) fn fit(s: &str, w: usize) -> String {
    let n = cols(s);
    if n <= w {
        return format!("{}{}", s, " ".repeat(w - n));
    }
    if w == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let cw = char_cols(c);
        if used + cw > w - 1 {
            break;
        }
        out.push(c);
        used += cw;
    }
    out.push('…');
    used += 1;
    out.push_str(&" ".repeat(w.saturating_sub(used)));
    out
}

/// Right-pads `s` with spaces to at least `w` columns (a width-aware `{:<w}`).
pub(super) fn pad(s: &str, w: usize) -> String {
    format!("{}{}", s, " ".repeat(w.saturating_sub(cols(s))))
}

/// Left-pads `s` with spaces to at least `w` columns (a width-aware `{:>w}`).
pub(super) fn pad_left(s: &str, w: usize) -> String {
    format!("{}{}", " ".repeat(w.saturating_sub(cols(s))), s)
}

/// A class icon in a fixed three-column cell with at least one space after it, so list columns
/// stay aligned whether the icon is narrow (♟) or wide (⚓).
pub(super) fn icon_cell(icon: char) -> String {
    let mut buf = [0u8; 4];
    pad(&format!("{} ", icon.encode_utf8(&mut buf)), 3)
}

/// Key-hint footer: keys in paper, descriptions faded, generous gaps instead of separators.
pub(super) fn key_hints(hints: &[(&str, &str)]) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    for (i, (key, what)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("   "));
        }
        spans.push(Span::styled(key.to_string(), bold(pal::PAPER)));
        spans.push(Span::styled(format!(" {}", what), st(pal::FADED)));
    }
    Line::from(spans)
}

/// Key hints trimmed to `width`: when the row is too long, hints are dropped from the end, but the
/// last one (by convention the way to the Handbook) always stays.
fn hints_fit<'a>(hints: &[(&'a str, &'a str)], width: u16) -> Vec<(&'a str, &'a str)> {
    let mut kept: Vec<(&str, &str)> = hints.to_vec();
    while kept.len() > 1 && key_hints(&kept).width() > width as usize {
        kept.remove(kept.len() - 2);
    }
    kept
}

/// Records each hint of a `key_hints` row drawn at (`x`, `y`) as a button pressing its key
/// (`lead` = columns before the first key). Hints such as "↑↓" or "r/e" are not buttons.
pub(super) fn register_hints(app: &App, x: u16, y: u16, lead: u16, hints: &[(&str, &str)]) {
    let mut cx = x + lead;
    let mut hits = app.buttons.borrow_mut();
    for (i, (key, what)) in hints.iter().enumerate() {
        if i > 0 {
            cx += 3;
        }
        let w = (Span::raw(key.to_string()).width() + Span::raw(format!(" {}", what)).width()) as u16;
        if let Some(code) = keycap_code(key) {
            hits.push((Rect { x: cx, y, width: w, height: 1 }, code));
        }
        cx += w;
    }
}

/// The bottom line of a screen: the latest status message, or the key hints fitted to the width
/// (each hint clickable).
pub(super) fn hints_bar(frame: &mut Frame, app: &App, area: Rect, hints: &[(&str, &str)]) {
    let area = Rect { height: 1, ..area };
    let line = match &app.status_message {
        Some(m) => Line::from(vec![
            Span::styled(" ▌ ", st(pal::BRASS)),
            Span::styled(m.clone(), bold(pal::PAPER)),
        ]),
        None => {
            let kept = hints_fit(hints, area.width);
            register_hints(app, area.x, area.y, 1, &kept);
            key_hints(&kept)
        }
    };
    frame.render_widget(Paragraph::new(line), area);
}

/// The key a keycap label stands for, so clicking the keycap can press it.
pub(super) fn keycap_code(label: &str) -> Option<KeyCode> {
    match label {
        "Enter" => Some(KeyCode::Enter),
        "Esc" => Some(KeyCode::Esc),
        "←" => Some(KeyCode::Left),
        "→" => Some(KeyCode::Right),
        "↑" => Some(KeyCode::Up),
        "↓" => Some(KeyCode::Down),
        "F5" => Some(KeyCode::F(5)),
        "Spacja" => Some(KeyCode::Char(' ')),
        _ => {
            let mut chars = label.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Some(KeyCode::Char(c)),
                _ => None,
            }
        }
    }
}

/// Columns taken by a row of keycaps (see `keycaps`).
fn keycaps_width(keys: &[(&str, &str, Color)]) -> usize {
    keycaps(keys).first().map(|l| l.width()).unwrap_or(0)
}

/// Records where `keycaps(keys)` was drawn (face row at `y`, starting at column `x`), so a click on a
/// key or its label presses that key.
pub(super) fn register_keycaps(app: &App, x: u16, y: u16, keys: &[(&str, &str, Color)]) {
    let mut cx = x + 1;
    let mut hits = app.buttons.borrow_mut();
    for (i, (key, what, _)) in keys.iter().enumerate() {
        if i > 0 {
            cx += 6;
        }
        let w = (Span::raw(format!(" {} ", key)).width() + Span::raw(format!("  {}", what)).width()) as u16;
        if let Some(code) = keycap_code(key) {
            hits.push((Rect { x: cx, y, width: w, height: 2 }, code));
        }
        cx += w;
    }
}

/// Bottom action bar of a sheet: a rule, an empty row, then the keycaps (face and side wall).
/// Keys that do not fit are dropped from the end; the drawn ones become clickable.
pub(super) fn action_bar(frame: &mut Frame, app: &App, area: Rect, keys: &[(&str, &str, Color)]) {
    let mut kept: Vec<(&str, &str, Color)> = keys.to_vec();
    while kept.len() > 1 && keycaps_width(&kept) > area.width as usize {
        kept.pop();
    }
    let mut lines = vec![Line::from("")];
    lines.extend(keycaps(&kept));
    frame.render_widget(
        Paragraph::new(lines).block(Block::default().borders(Borders::TOP).border_style(st(pal::RULE))),
        area,
    );
    register_keycaps(app, area.x, area.y + 2, &kept);
}

/// Starts a new topmost sheet: keycaps drawn underneath it are no longer clickable.
pub(super) fn begin_sheet(app: &App) {
    app.buttons.borrow_mut().clear();
}

/// Left-margin year mark for the campaign timeline, derived from the campaign's `years` field:
/// "58–51 p.n.e." → "58 p.n.e.", "3018–3019 TE" → "3018 TE", "2378–2381 (22–19 BBY)" → "2378".
fn year_mark(years: &str) -> String {
    let first: String = years
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let suffix = if years.contains('(') {
        String::new()
    } else {
        let after_last_digit = years
            .rfind(|c: char| c.is_ascii_digit())
            .map(|i| years[i + 1..].trim())
            .unwrap_or("");
        if after_last_digit.chars().any(|c| c.is_alphabetic()) {
            after_last_digit.to_string()
        } else {
            String::new()
        }
    };
    if suffix.is_empty() {
        first
    } else {
        format!("{} {}", first, suffix)
    }
}

/// Honeycomb strip of flat-top hexes with the wordmark set into it (text mode banner).
fn honeycomb_banner(width: u16) -> Vec<Line<'static>> {
    let w = width as usize;
    let tile = |a: &str, offset: usize| -> String {
        a.chars().cycle().skip(offset).take(w).collect()
    };
    let top = tile("/  \\__", 0);
    let mid = tile("\\__/  ", 0);
    let bot = tile("/  \\__", 0);

    let word = " BlitzTerm ";
    let wl = word.chars().count();
    let start = w.saturating_sub(wl) / 2;
    let mid_chars: Vec<char> = mid.chars().collect();
    let left: String = mid_chars.iter().take(start).collect();
    let right: String = mid_chars.iter().skip(start + wl).collect();

    // Two "counters" on the honeycomb: own forces left in blue pencil, the enemy right in red.
    let place = |line: &str, at: usize, glyph: char| -> Vec<Span<'static>> {
        let chars: Vec<char> = line.chars().collect();
        if at + 2 >= chars.len() {
            return vec![Span::styled(line.to_string(), st(pal::RULE))];
        }
        vec![
            Span::styled(chars[..at].iter().collect::<String>(), st(pal::RULE)),
            Span::styled(format!("{} ", glyph), bold(if glyph == '♞' { pal::RED } else { pal::BLUE })),
            Span::styled(chars[at + 2..].iter().collect::<String>(), st(pal::RULE)),
        ]
    };
    // Cell interiors on the top/bottom rows sit at offsets 1..=2 of every 6-column tile.
    let blue_at = (start / 2 / 6) * 6 + 1;
    let red_at = ((start + wl + (w - start - wl) / 2) / 6) * 6 + 1;

    vec![
        Line::from(place(&top, blue_at, '♟')),
        Line::from(vec![
            Span::styled(left, st(pal::RULE)),
            Span::styled(word, bold(pal::PAPER)),
            Span::styled(right, st(pal::RULE)),
        ]),
        Line::from(place(&bot, red_at, '♞')),
        Line::from(Span::styled(
            "Turowa strategia operacyjna na mapie heksagonalnej",
            st(pal::FADED),
        ))
        .alignment(Alignment::Center),
    ]
}

pub(super) fn draw_main_menu(frame: &mut Frame, app: &mut App, gfx: &mut GfxRenderer) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(pal::TABLE)), area);

    let header_h = if app.pixel_mode {
        (area.height / 4).clamp(8, 12)
    } else {
        5
    };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_h),
            Constraint::Min(10),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(area);

    if app.pixel_mode {
        let banner_rect = gfx.ensure_menu_banner(chunks[0]);
        if let Some(proto) = gfx.menu_banner_proto.as_mut() {
            frame.render_stateful_widget(StatefulImage::default(), banner_rect, proto);
        }
    } else {
        let banner_area = Rect { y: chunks[0].y + 1, height: chunks[0].height.saturating_sub(1), ..chunks[0] };
        frame.render_widget(Paragraph::new(honeycomb_banner(banner_area.width)), banner_area);
    }

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(44), Constraint::Percentage(56)])
        .spacing(1)
        .split(Rect { x: chunks[1].x + 1, width: chunks[1].width.saturating_sub(2), ..chunks[1] });

    // Both panels are sheets raised off the table (bevel + shadow); the active list carries the blue stroke.
    let (left, right) = (sheet_rect(body[0]), sheet_rect(body[1]));
    draw_campaign_timeline(frame, app, left);
    raise_sheet(frame.buffer_mut(), left, pal::BLUE);
    draw_campaign_file(frame, app, gfx, right);
    raise_sheet(frame.buffer_mut(), right, pal::RULE);

    // Load-game strip (clickable): the whole rect is the hit area used by `handle_mouse`.
    app.menu_load_rect = chunks[2];
    let load_lines = if let Some(summary) = &app.save_summary {
        let what = format!("Wczytaj zapis: {}", summary);
        register_keycaps(app, chunks[2].x, chunks[2].y + 1, &[("w", what.as_str(), pal::BLUE)]);
        keycaps(&[("w", what.as_str(), pal::BLUE)])
    } else if app.save_path.exists() {
        vec![Line::from(Span::styled(
            format!(
                "  Plik zapisu {} jest uszkodzony i nie da się go wczytać. Nowy zapis (F5) go zastąpi.",
                app.save_path.display()
            ),
            st(pal::RED),
        ))]
    } else {
        vec![Line::from(Span::styled(
            "  Brak zapisu. Grę zapiszesz klawiszem F5 lub Shift+S w bitwie albo w Sztabie.",
            st(pal::FADED),
        ))]
    };
    frame.render_widget(
        Paragraph::new(load_lines),
        Rect { y: chunks[2].y + 1, height: chunks[2].height.saturating_sub(1), ..chunks[2] },
    );

    let hints: Vec<(&str, &str)> = if app.dev_mode {
        vec![
            ("↑↓", "kampania"),
            ("←→ / 1–9", "scenariusz (tryb deweloperski)"),
            ("Enter", "start"),
            ("w", "wczytaj"),
            ("Ctrl+Q", "wyjście"),
            ("?", "pomoc"),
        ]
    } else {
        vec![
            ("↑↓", "kampania"),
            ("Enter", "nowa kampania"),
            ("w", "wczytaj zapis"),
            ("Ctrl+Q", "wyjście"),
            ("?", "pomoc"),
        ]
    };
    hints_bar(frame, app, chunks[3], &hints);
}

/// Left panel: all campaigns as one chronological timeline (year marks in the margin, a rail of nodes).
fn draw_campaign_timeline(frame: &mut Frame, app: &App, area: Rect) {
    let block = panel("Kampanie", true);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    bevel(frame.buffer_mut(), area);

    if app.campaigns.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(" Nie znaleziono żadnej kampanii.", bold(pal::PAPER))),
                Line::from(Span::styled(
                    " Umieść katalogi kampanii w ./campaigns/ i uruchom grę ponownie.",
                    st(pal::FADED),
                )),
            ])
            .wrap(Wrap { trim: false }),
            inner,
        );
        return;
    }

    let gutter = app
        .campaigns
        .iter()
        .map(|c| cols(&year_mark(&c.meta.years)))
        .max()
        .unwrap_or(4)
        .min(12);
    let name_w = (inner.width as usize).saturating_sub(gutter + 5);

    // Two rows per campaign; scroll so the selected campaign always stays in view.
    let per_page = ((inner.height as usize) / 2).max(1);
    let sel = app.selected_campaign.min(app.campaigns.len() - 1);
    let start = if sel >= per_page { sel + 1 - per_page } else { 0 };
    app.pick_list.set(Some(ListHit { rows: inner, first: start, per: 2 }));

    let mut lines = Vec::new();
    let mut prev_mark = String::new();
    for (i, c) in app.campaigns.iter().enumerate() {
        let mark = year_mark(&c.meta.years);
        if i >= start && i < start + per_page {
            let is_sel = i == sel;
            // Campaigns starting in the same year share one mark; the rail just continues.
            let shown_mark = if mark == prev_mark && i != start { String::new() } else { mark.clone() };
            lines.push(Line::from(vec![
                Span::styled(
                    format!(" {} ", pad_left(&shown_mark, gutter)),
                    if is_sel { bold(pal::PAPER) } else { st(pal::FADED) },
                ),
                Span::styled(
                    if is_sel { "◉ " } else { "● " },
                    st(if is_sel { pal::BLUE } else { pal::RULE }),
                ),
                Span::styled(
                    fit(&c.meta.name, name_w),
                    if is_sel { bold(pal::PAPER) } else { st(pal::PAPER) },
                ),
            ]));
            let is_last = i + 1 == app.campaigns.len();
            let rail = if is_last { "  " } else { "│ " };
            let detail = if is_sel {
                fit(
                    &format!("{} bitew, {}", c.scenarios.len(), c.meta.era),
                    name_w,
                )
            } else {
                String::new()
            };
            lines.push(Line::from(vec![
                Span::raw(format!(" {:>w$} ", "", w = gutter)),
                Span::styled(rail, st(pal::RULE)),
                Span::styled(detail, st(pal::BLUE)),
            ]));
        }
        prev_mark = mark;
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Right panel: the selected campaign's file — description, belligerents and the battle route.
fn draw_campaign_file(frame: &mut Frame, app: &App, gfx: &mut GfxRenderer, area: Rect) {
    let title = if app.dev_mode { "Teczka kampanii (tryb deweloperski)" } else { "Teczka kampanii" };
    let block = panel(title, false);
    let mut inner = block.inner(area);
    frame.render_widget(block, area);
    bevel(frame.buffer_mut(), area);
    let Some(camp) = app.campaigns.get(app.selected_campaign) else {
        return;
    };

    if app.pixel_mode && inner.height >= 16 {
        // Show the illustration close to its native 16:9 framing (capped at half the panel).
        let (fw, fh) = gfx.font_size();
        let native_rows = (inner.width as u32 * fw.max(1) as u32 * 9 / 16 / fh.max(1) as u32) as u16;
        let preview_h = native_rows.clamp(6, inner.height / 2);
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(preview_h), Constraint::Min(6)])
            .split(inner);
        gfx.ensure_campaign_preview(split[0], &camp.meta.id, &camp.meta.era);
        if let Some(proto) = gfx.camp_preview_proto.as_mut() {
            frame.render_stateful_widget(StatefulImage::default(), split[0], proto);
        }
        inner = split[1];
    }
    let mut inner = Rect {
        x: inner.x + 1,
        width: inner.width.saturating_sub(2),
        ..inner
    };

    // Text mode gets the same situation map, drawn with half-block characters (2 pixels per cell).
    if !app.pixel_mode && inner.height >= 18 && inner.width >= 24 {
        // Half-block pixels are square, so 16:9 needs width × 9/16 pixels = width × 9/32 rows.
        let map_h = (inner.width * 9 / 32).clamp(5, inner.height * 2 / 5);
        let area = Rect { height: map_h, ..inner };
        if let Some(lines) = halfblock_illustration(&camp.meta.id, area.width, area.height) {
            frame.render_widget(Paragraph::new(lines), area);
        }
        inner = Rect {
            y: inner.y + map_h + 1,
            height: inner.height.saturating_sub(map_h + 1),
            ..inner
        };
    }

    let n = camp.scenarios.len();
    let route_h = (n as u16 + 2).min(inner.height / 2 + 2);
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(2),
            Constraint::Length(2),
            Constraint::Length(route_h),
        ])
        .split(inner);

    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(camp.meta.name.clone(), bold(pal::PAPER))),
            Line::from(Span::styled(
                format!("{}, {}", camp.meta.era, camp.meta.years),
                st(pal::FADED),
            )),
        ]),
        parts[0],
    );
    frame.render_widget(
        Paragraph::new(Span::styled(camp.meta.description.clone(), st(pal::PAPER)))
            .wrap(Wrap { trim: true }),
        parts[1],
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                camp.meta.player_faction.name.clone(),
                bold(parse_color(&camp.meta.player_faction.color)),
            ),
            Span::styled("  przeciw  ", st(pal::FADED)),
            Span::styled(
                camp.meta.enemy_faction.name.clone(),
                bold(parse_color(&camp.meta.enemy_faction.color)),
            ),
        ])),
        parts[2],
    );

    // Battle route: a real sequence, so it gets numbers and a connecting rail.
    let active = if app.dev_mode { app.selected_scenario.min(n.saturating_sub(1)) } else { 0 };
    let rows = (parts[3].height as usize).saturating_sub(1).max(1);
    let start = if active >= rows { active + 1 - rows } else { 0 };
    let w = parts[3].width as usize;
    // Row: "nn " + joint + marker + name + "  " + date + "  nn tur" = 17 fixed columns.
    let date_w = camp
        .scenarios
        .iter()
        .map(|s| cols(&s.date))
        .max()
        .unwrap_or(0)
        .min(w / 4);
    let name_w = w.saturating_sub(17 + date_w);

    let mut route = vec![Line::from(Span::styled(
        if app.dev_mode { "Szlak bojowy  (←→ wybór bitwy)" } else { "Szlak bojowy" },
        bold(pal::PAPER),
    ))];
    for (i, sc) in camp.scenarios.iter().enumerate().skip(start).take(rows) {
        let is_active = i == active;
        let joint = if n == 1 {
            "─"
        } else if i == 0 {
            "┌"
        } else if i + 1 == n {
            "└"
        } else {
            "├"
        };
        route.push(Line::from(vec![
            Span::styled(format!("{:>2} ", i + 1), st(pal::FADED)),
            Span::styled(format!("{} ", joint), st(pal::RULE)),
            Span::styled(
                if is_active { "● " } else { "  " },
                st(pal::BLUE),
            ),
            Span::styled(
                fit(&sc.name, name_w),
                if is_active { bold(pal::PAPER) } else { st(pal::PAPER) },
            ),
            Span::styled(format!("  {}", pad_left(fit(&sc.date, date_w).trim_end(), date_w)), st(pal::FADED)),
            Span::styled(format!("  {:>2} tur", sc.max_turns), st(pal::FADED)),
        ]));
    }
    frame.render_widget(Paragraph::new(route), parts[3]);
}

/// Renders the campaign illustration as `cols × rows` half-block cells: each cell shows two
/// vertically stacked pixels (`▀` with foreground = upper pixel, background = lower pixel).
pub(super) fn halfblock_illustration(campaign_id: &str, cols: u16, rows: u16) -> Option<Vec<Line<'static>>> {
    let (pw, ph) = (cols as u32, rows as u32 * 2);
    let img = crate::gfx::campaign_illustration_thumb(campaign_id, pw, ph)?;
    let px = |x: u32, y: u32| {
        let p = img.get_pixel(x, y);
        Color::Rgb(p[0], p[1], p[2])
    };
    Some(
        (0..rows as u32)
            .map(|row| {
                Line::from(
                    (0..pw)
                        .map(|x| Span::styled("▀", Style::default().fg(px(x, row * 2)).bg(px(x, row * 2 + 1))))
                        .collect::<Vec<_>>(),
                )
            })
            .collect(),
    )
}

/// Strength as pips: one per step up to 10 (red when ≤ 3), veteran overstrength steps in brass.
/// In `compact` mode (narrow panels) overstrength is shown only by the brass number, not extra pips.
pub(super) fn strength_pips(strength: i32, compact: bool) -> Vec<Span<'static>> {
    let s = strength.max(0);
    let base = s.min(10) as usize;
    let over = (s - 10).max(0) as usize;
    let col = if s <= 3 { pal::RED } else { pal::PAPER };
    if compact {
        return vec![
            Span::styled(format!("{:>2} ", s), bold(if over > 0 { pal::BRASS } else { col })),
            Span::styled("▮".repeat(base), st(col)),
            Span::styled("▯".repeat(10 - base), st(pal::RULE)),
        ];
    }
    let mut spans = vec![
        Span::styled(format!("{:>2} ", s), bold(col)),
        Span::styled("▮".repeat(base), st(col)),
        Span::styled("▯".repeat(10 - base), st(pal::RULE)),
    ];
    if over > 0 {
        spans.push(Span::styled("▮".repeat(over), st(pal::BRASS)));
    }
    spans.push(Span::raw(" ".repeat(5 - over.min(5))));
    spans
}

pub(super) fn star_spans(stars: i32) -> Vec<Span<'static>> {
    let s = stars.clamp(0, 5) as usize;
    vec![
        Span::styled("★".repeat(s), st(pal::BRASS)),
        Span::styled("☆".repeat(5 - s), st(pal::RULE)),
    ]
}

/// One line of the HQ price list: key, action, and a right-aligned cost (red when unaffordable).
fn ledger_row(key: &str, what: String, cost: Option<i32>, prestige: i32, width: usize) -> Line<'static> {
    let cost_str = match cost {
        Some(c) if c < 0 => format!("+{}", -c),
        Some(c) => c.to_string(),
        None => String::new(),
    };
    let affordable = cost.map(|c| c <= prestige).unwrap_or(true);
    let what_w = width.saturating_sub(3 + cols(&cost_str) + 1);
    Line::from(vec![
        Span::styled(format!("{:<3}", key), bold(pal::BLUE)),
        Span::styled(fit(&what, what_w), st(pal::PAPER)),
        Span::styled(
            format!(" {}", cost_str),
            if affordable { st(pal::BRASS) } else { bold(pal::RED) },
        ),
    ])
}

pub(super) fn draw_campaign_hq(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(pal::TABLE)), area);
    let Some(prog) = &app.progress else { return };
    let Some(camp) = app.current_campaign() else { return };
    let next_sc = camp.scenarios.get(prog.scenario_idx);
    let theme = camp.meta.theme;

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(10),
            Constraint::Length(1),
        ])
        .split(area);

    // Header ledger: where we are, what we can spend, and what comes next.
    let next_name = next_sc
        .map(|s| format!("{}/{} {}", prog.scenario_idx + 1, camp.scenarios.len(), s.name))
        .unwrap_or_else(|| "koniec kampanii".to_string());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" Sztab kampanii  ", bold(pal::PAPER)),
            Span::styled(camp.meta.name.clone(), st(pal::FADED)),
            Span::raw("     "),
            Span::styled("Prestiż ", st(pal::FADED)),
            Span::styled(prog.prestige.to_string(), bold(pal::BRASS)),
            Span::raw("     "),
            Span::styled("Rdzeń ", st(pal::FADED)),
            Span::styled(format!("{}/{}", prog.core_army.len(), MAX_CORE_UNITS), bold(pal::PAPER)),
            Span::raw("     "),
            Span::styled("Następna bitwa ", st(pal::FADED)),
            Span::styled(next_name.clone(), bold(pal::BLUE)),
        ]))
        .block(Block::default().borders(Borders::BOTTOM).border_style(st(pal::RULE))),
        chunks[0],
    );

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(57), Constraint::Percentage(43)])
        .spacing(1)
        .split(Rect { x: chunks[1].x + 1, width: chunks[1].width.saturating_sub(2), ..chunks[1] });
    let body = [sheet_rect(body[0]), sheet_rect(body[1])];

    draw_hq_roster(frame, app, body[0]);

    match app.hq_mode {
        HqMode::Roster => {
            let block = panel("Karta oddziału", false);
            let inner = block.inner(body[1]);
            frame.render_widget(block, body[1]);
            bevel(frame.buffer_mut(), body[1]);
            let inner = Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner };
            let w = inner.width as usize;
            let mut lines: Vec<Line> = Vec::new();
            let mut ledger: Vec<Line> = Vec::new();
            if let Some(cu) = prog.core_army.get(app.hq_unit_idx) {
                if let Some(ut) = camp.unit_types.get(&cu.type_id) {
                    lines.push(Line::from(vec![
                        Span::styled(format!("{} ", ut.class.icon_for(theme)), bold(pal::BLUE)),
                        Span::styled(cu.name.clone(), bold(pal::PAPER)),
                    ]));
                    lines.push(Line::from(Span::styled(
                        format!("  {}, {}", ut.name, ut.class.label_for(theme).to_lowercase()),
                        st(pal::FADED),
                    )));
                    lines.push(Line::from(""));
                    let label = |s: &str| Span::styled(format!("{:<10}", s), st(pal::FADED));
                    let mut s_line = vec![label("Siła")];
                    s_line.extend(strength_pips(cu.strength, false));
                    lines.push(Line::from(s_line));
                    let mut x_line = vec![label("Dośw.")];
                    x_line.extend(star_spans(cu.stars()));
                    x_line.push(Span::styled(format!("  {} PD", cu.experience), st(pal::FADED)));
                    lines.push(Line::from(x_line));
                    let num = |v: i32| Span::styled(format!("{:<4}", v), st(pal::PAPER));
                    let small = |s: &str| Span::styled(s.to_string(), st(pal::FADED));
                    lines.push(Line::from(vec![
                        label("Atak"),
                        small("M "),
                        num(ut.soft_attack),
                        small("T "),
                        num(ut.hard_attack),
                    ]));
                    lines.push(Line::from(vec![
                        label("Obrona"),
                        small("O "),
                        num(ut.defense),
                        small("B "),
                        num(ut.close_defense),
                    ]));
                    lines.push(Line::from(vec![
                        label("Ruch"),
                        num(ut.movement),
                        small("  Zasięg "),
                        num(ut.range),
                    ]));
                    if let Some(tr) = cu.transport_id.as_deref() {
                        let tr_name = camp.unit_types.get(tr).map(|t| t.name.as_str()).unwrap_or(tr);
                        lines.push(Line::from(vec![
                            label("Transport"),
                            Span::styled(format!("▤ {}", tr_name), st(pal::PAPER)),
                        ]));
                    }
                    if ut.is_engineer {
                        lines.push(Line::from(vec![
                            label("Saperzy"),
                            Span::styled(
                                "ignorują okopanie, +3 przeciw fortom, most pontonowy",
                                st(pal::PAPER),
                            ),
                        ]));
                    }
                    for (hi, h) in cu.heroes.iter().enumerate() {
                        lines.push(Line::from(vec![
                            label(if hi == 0 { "Odznacz." } else { "" }),
                            Span::styled(format!("🏅 {}", h.label()), st(pal::BRASS)),
                        ]));
                    }
                    if !ut.description.is_empty() {
                        lines.push(Line::from(""));
                        lines.push(Line::from(Span::styled(
                            ut.description.clone(),
                            st(pal::FADED),
                        )));
                    }

                    // Price list of everything the staff can do for this unit (pinned above the briefing key).
                    let missing = 10 - cu.strength;
                    if missing > 0 {
                        let base = ((ut.cost * missing) as f64 / 10.0).ceil() as i32;
                        ledger.push(ledger_row(
                            "r",
                            format!("Uzupełnienia regularne (+{})", missing),
                            Some(base.max(10)),
                            prog.prestige,
                            w,
                        ));
                        ledger.push(ledger_row(
                            "e",
                            "Uzupełnienia elitarne (bez utraty PD)".to_string(),
                            Some(((base * 3) / 2).max(10)),
                            prog.prestige,
                            w,
                        ));
                    } else {
                        let max_os = cu.max_overstrength();
                        if cu.stars() == 0 {
                            ledger.push(Line::from(Span::styled(
                                "   Pełny stan. Przepełnienie (o) wymaga 1 ★ doświadczenia.",
                                st(pal::FADED),
                            )));
                        } else if cu.strength < max_os {
                            ledger.push(ledger_row(
                                "o",
                                format!("Przepełnienie weterana do {}/{}", cu.strength + 1, max_os),
                                Some(overstrength_step_cost(ut)),
                                prog.prestige,
                                w,
                            ));
                        } else {
                            ledger.push(Line::from(Span::styled(
                                format!("   Maksymalne przepełnienie ({}/{}).", cu.strength, max_os),
                                st(pal::FADED),
                            )));
                        }
                    }
                    let upgs = app.hq_current_upgrade_options();
                    if let Some(cheapest) = upgs.iter().map(|u| u.2).min() {
                        ledger.push(ledger_row(
                            "u",
                            format!("Ulepszenie ({} do wyboru, od)", upgs.len()),
                            Some(cheapest),
                            prog.prestige,
                            w,
                        ));
                    }
                    let tr_opts = app.hq_transport_options();
                    if let Some(cheapest) = tr_opts.iter().map(|t| t.2).min() {
                        ledger.push(ledger_row(
                            "m",
                            format!("Transport organiczny ({} do wyboru, od)", tr_opts.len()),
                            Some(cheapest),
                            prog.prestige,
                            w,
                        ));
                    }
                    let refund = (ut.cost * 3) / 10;
                    ledger.push(ledger_row(
                        "x",
                        "Rozwiązanie oddziału (zwrot)".to_string(),
                        Some(-refund),
                        prog.prestige,
                        w,
                    ));
                }
            }
            ledger.push(ledger_row(
                "p",
                "Werbunek nowego oddziału".to_string(),
                None,
                prog.prestige,
                w,
            ));

            // The unit's file on top; the price list and the primary action pinned to the bottom,
            // always in the same place. Price-list rows with a key are clickable.
            let ledger_h = ledger.len() as u16 + 2;
            let parts = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(1), Constraint::Length(ledger_h), Constraint::Length(4)])
                .split(inner);
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), parts[0]);
            let ledger_area = parts[1];
            let mut price = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled(fit("Działania", w.saturating_sub(6)), bold(pal::PAPER)),
                    Span::styled(" koszt", st(pal::FADED)),
                ]),
            ];
            for (i, row) in ledger.iter().enumerate() {
                let key = row.spans.first().map(|s| s.content.trim().to_string()).unwrap_or_default();
                let y = ledger_area.y + 2 + i as u16;
                if let Some(code) = keycap_code(&key) {
                    if y < ledger_area.bottom() {
                        app.buttons.borrow_mut().push((Rect { y, height: 1, ..ledger_area }, code));
                    }
                }
            }
            price.extend(ledger);
            frame.render_widget(Paragraph::new(price), ledger_area);
            let parts = [parts[0], parts[2]];
            let brief = format!("Odprawa: {}", next_sc.map(|s| s.name.as_str()).unwrap_or("koniec kampanii"));
            action_bar(frame, app, parts[1], &[("Enter", brief.as_str(), pal::BLUE)]);
        }
        HqMode::Upgrade => {
            let opts = app.hq_current_upgrade_options();
            let rows: Vec<(String, String, i32, char)> = opts
                .iter()
                .map(|(tid, name, cost)| {
                    let icon = camp.unit_types.get(tid).map(|u| u.class.icon_for(theme)).unwrap_or('▸');
                    (tid.clone(), name.clone(), *cost, icon)
                })
                .collect();
            let detail = draw_hq_picker(frame, app, body[1], "Ulepszenie", &rows, prog.prestige);
            let comp_lines = match (prog.core_army.get(app.hq_unit_idx), opts.get(app.hq_sub_idx)) {
                (Some(cu), Some((tid, _, _))) => match (camp.unit_types.get(&cu.type_id), camp.unit_types.get(tid)) {
                    (Some(from_ut), Some(to_ut)) => build_upgrade_comparison_lines(from_ut, to_ut, theme),
                    _ => vec![],
                },
                _ => vec![],
            };
            let cost = opts.get(app.hq_sub_idx).map(|o| o.2);
            draw_hq_detail(frame, app, detail, "Porównanie parametrów", comp_lines, "Ulepsz", cost, prog.prestige);
        }
        HqMode::Purchase => {
            let units = app.hq_purchasable_units();
            let rows: Vec<(String, String, i32, char)> = units
                .iter()
                .map(|(tid, name, cost)| {
                    let icon = camp.unit_types.get(tid).map(|u| u.class.icon_for(theme)).unwrap_or('♟');
                    (tid.clone(), name.clone(), *cost, icon)
                })
                .collect();
            let detail = draw_hq_picker(frame, app, body[1], "Werbunek do armii rdzeniowej", &rows, prog.prestige);
            let sel = units.get(app.hq_sub_idx);
            let card = sel
                .and_then(|(tid, _, _)| camp.unit_types.get(tid))
                .map(|ut| type_card_lines(ut, theme))
                .unwrap_or_default();
            draw_hq_detail(frame, app, detail, "Karta typu", card, "Zwerbuj", sel.map(|u| u.2), prog.prestige);
        }
        HqMode::Transport => {
            let opts = app.hq_transport_options();
            let rows: Vec<(String, String, i32, char)> = opts
                .iter()
                .map(|(tid, name, cost)| {
                    let mov = camp.unit_types.get(tid).map(|t| t.movement).unwrap_or(0);
                    (tid.clone(), format!("{}  (ruch {})", name, mov), *cost, '▤')
                })
                .collect();
            let detail = draw_hq_picker(frame, app, body[1], "Transport organiczny", &rows, prog.prestige);
            let sel = opts.get(app.hq_sub_idx);
            let mut card = Vec::new();
            if let (Some((tid, _, _)), Some(cu)) = (sel, prog.core_army.get(app.hq_unit_idx)) {
                if let (Some(tr), Some(ut)) = (camp.unit_types.get(tid), camp.unit_types.get(&cu.type_id)) {
                    card.push(Line::from(vec![
                        Span::styled(format!("{:<12}", "Ruch"), st(pal::FADED)),
                        Span::styled(format!("{} pieszo", ut.movement), st(pal::PAPER)),
                        Span::styled("  ▸  ", st(pal::RULE)),
                        Span::styled(format!("{} w transporcie", tr.movement), bold(pal::BLUE)),
                    ]));
                    card.push(Line::from(vec![
                        Span::styled(format!("{:<12}", "Obrona"), st(pal::FADED)),
                        Span::styled(format!("O {}  B {} w czasie jazdy", tr.defense, tr.close_defense), st(pal::PAPER)),
                    ]));
                    card.push(Line::from(""));
                    card.push(Line::from(Span::styled(
                        "W transporcie oddział nie atakuje; przed walką wysiądź klawiszem m.",
                        st(pal::FADED),
                    )));
                    if !tr.description.is_empty() {
                        card.push(Line::from(""));
                        card.push(Line::from(Span::styled(tr.description.clone(), st(pal::FADED))));
                    }
                }
            }
            draw_hq_detail(frame, app, detail, "Co zmieni transport", card, "Kup transport", sel.map(|o| o.2), prog.prestige);
        }
    }

    // Raise both panels off the table; the blue stroke marks the panel that has focus.
    let roster_focus = app.hq_mode == HqMode::Roster;
    raise_sheet(frame.buffer_mut(), body[0], if roster_focus { pal::BLUE } else { pal::RULE });
    raise_sheet(frame.buffer_mut(), body[1], if roster_focus { pal::RULE } else { pal::BLUE });

    let hints: Vec<(&str, &str)> = match app.hq_mode {
        HqMode::Roster => vec![
            // Most important first (narrow rows drop from the end, "?" stays); m, o and x are
            // also on the unit card's price list.
            ("↑↓", "oddział"),
            ("Enter", "odprawa"),
            ("Ctrl+Q", "menu"),
            ("F5", "zapisz"),
            ("r/e", "uzupełnij"),
            ("u", "ulepsz"),
            ("p", "werbuj"),
            ("m", "transport"),
            ("o", "przepełnij"),
            ("x", "rozwiąż"),
            ("?", "pomoc"),
        ],
        _ => vec![("↑↓", "wybór"), ("Enter", "zatwierdź"), ("Esc", "wróć do ewidencji"), ("?", "pomoc")],
    };
    hints_bar(frame, app, chunks[2], &hints);
}

/// Left panel of the HQ: the core army as an order-of-battle table.
fn draw_hq_roster(frame: &mut Frame, app: &App, area: Rect) {
    let (Some(prog), Some(camp)) = (&app.progress, app.current_campaign()) else {
        return;
    };
    let block = panel("Armia rdzeniowa", app.hq_mode == HqMode::Roster);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    bevel(frame.buffer_mut(), area);

    // Columns: marker (1) + icon cell (4) | name | " " type | " " strength "nn " + 15 pips | " " stars (5) | extras (6).
    // Narrow panels switch to a compact form: "nn " + 10 pips and "n★".
    let compact = inner.width < 70;
    let (str_w, star_w) = if compact { (13, 2) } else { (18, 5) };
    let fixed = 5 + 1 + 1 + str_w + 1 + star_w + 6;
    let flex = (inner.width as usize).saturating_sub(fixed);
    let name_w = (flex * 58 / 100).max(8);
    let type_w = flex.saturating_sub(name_w);

    let mut lines = vec![Line::from(Span::styled(
        format!(
            "     {} {} {} {}",
            fit("Oddział", name_w),
            fit("Typ", type_w),
            fit("Siła", str_w),
            "Dośw."
        ),
        st(pal::FADED),
    ))];

    let rows = (inner.height as usize).saturating_sub(1).max(1);
    let sel = app.hq_unit_idx;
    let start = if sel >= rows { sel + 1 - rows } else { 0 };
    app.roster_list.set(Some(ListHit {
        rows: Rect { y: inner.y + 1, height: inner.height.saturating_sub(1), ..inner },
        first: start,
        per: 1,
    }));
    for (i, cu) in prog.core_army.iter().enumerate().skip(start).take(rows) {
        let is_sel = i == sel;
        let ut = camp.unit_types.get(&cu.type_id);
        let icon = ut.map(|u| u.class.icon_for(camp.meta.theme)).unwrap_or('♟');
        let ut_name = ut.map(|u| u.name.as_str()).unwrap_or(cu.type_id.as_str());
        let row_bg = if is_sel { pal::ROW_SEL } else { pal::TABLE };
        let mut spans = vec![
            Span::styled(if is_sel { "▌" } else { " " }, st(pal::BLUE)),
            Span::styled(format!(" {}", icon_cell(icon)), st(if is_sel { pal::BLUE } else { pal::FADED })),
            Span::styled(
                fit(&cu.name, name_w),
                if is_sel { bold(pal::PAPER) } else { st(pal::PAPER) },
            ),
            Span::styled(format!(" {}", fit(ut_name, type_w)), st(pal::FADED)),
            Span::raw(" "),
        ];
        spans.extend(strength_pips(cu.strength, compact));
        spans.push(Span::raw(" "));
        if compact {
            spans.push(Span::styled(format!("{}★", cu.stars()), st(pal::BRASS)));
        } else {
            spans.extend(star_spans(cu.stars()));
        }
        let mut extras = String::new();
        if !cu.heroes.is_empty() {
            extras.push_str(&format!(" 🏅 {}", cu.heroes.len()));
        }
        if cu.transport_id.is_some() {
            extras.push_str(" ▤ ");
        }
        spans.push(Span::styled(extras, st(pal::BRASS)));
        lines.push(Line::from(spans).style(Style::default().bg(row_bg)));
    }
    if prog.core_army.is_empty() {
        lines.push(Line::from(Span::styled(
            "     Brak oddziałów. Zwerbuj pierwszy klawiszem p.",
            st(pal::FADED),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Right-panel picker of the HQ Upgrade / Purchase / Transport modes: the option list on top
/// (clickable), returning the area left below it for the selected option's details.
fn draw_hq_picker(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    title: &str,
    rows: &[(String, String, i32, char)],
    prestige: i32,
) -> Rect {
    let list_h = (rows.len() as u16 + 2).clamp(4, (area.height / 2).max(4));
    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(list_h), Constraint::Min(6)])
        .split(area);
    let block = panel(title, true);
    let inner = block.inner(split[0]);
    frame.render_widget(block, split[0]);
    bevel(frame.buffer_mut(), split[0]);
    let sel = app.hq_sub_idx;
    let w = inner.width as usize;
    let visible = (inner.height as usize).max(1);
    let start = if sel >= visible { sel + 1 - visible } else { 0 };
    app.pick_list.set(Some(ListHit { rows: inner, first: start, per: 1 }));
    let lines: Vec<Line> = if rows.is_empty() {
        vec![Line::from(Span::styled("  Nic do wyboru.", st(pal::FADED)))]
    } else {
        rows.iter()
            .enumerate()
            .skip(start)
            .take(visible)
            .map(|(i, (_, name, cost, icon))| {
                let is_sel = i == sel;
                let afford = prestige >= *cost;
                let cost_str = cost.to_string();
                let name_w = w.saturating_sub(5 + cost_str.len() + 1);
                Line::from(vec![
                    Span::styled(if is_sel { "▌" } else { " " }, st(pal::BLUE)),
                    Span::styled(format!(" {}", icon_cell(*icon)), st(if is_sel { pal::BLUE } else { pal::FADED })),
                    Span::styled(
                        fit(name, name_w),
                        if !afford {
                            st(pal::FADED)
                        } else if is_sel {
                            bold(pal::PAPER)
                        } else {
                            st(pal::PAPER)
                        },
                    ),
                    Span::styled(
                        format!(" {}", cost_str),
                        if afford { st(pal::BRASS) } else { bold(pal::RED) },
                    ),
                ])
                .style(Style::default().bg(if is_sel { pal::ROW_SEL } else { pal::TABLE }))
            })
            .collect()
    };
    frame.render_widget(Paragraph::new(lines), inner);
    split[1]
}

/// Details of the option selected in an HQ picker, with the action pinned to the bottom as keys
/// named by what they do ("Ulepsz za 120"), or the missing prestige when it cannot be afforded.
#[allow(clippy::too_many_arguments)]
fn draw_hq_detail(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    title: &str,
    lines: Vec<Line<'static>>,
    verb: &str,
    cost: Option<i32>,
    prestige: i32,
) {
    let block = panel(title, false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    bevel(frame.buffer_mut(), area);
    let inner = Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner };
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(4)])
        .split(inner);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), parts[0]);
    let label = match cost {
        Some(c) if c <= prestige => format!("{} za {}", verb, c),
        Some(c) => format!("Brakuje {} prestiżu", c - prestige),
        None => "Nic do wyboru".to_string(),
    };
    let ok = cost.map(|c| c <= prestige).unwrap_or(false);
    action_bar(
        frame,
        app,
        parts[1],
        &[("Enter", label.as_str(), if ok { pal::BLUE } else { pal::RULE }), ("Esc", "Anuluj", pal::FADED)],
    );
}

/// Parameters of a unit type as a compact card (HQ recruitment, in-battle recruitment).
pub(super) fn type_card_lines(ut: &crate::data::UnitType, theme: CampaignTheme) -> Vec<Line<'static>> {
    let label = |s: &str| Span::styled(format!("{:<12}", s), st(pal::FADED));
    let v = |s: String| Span::styled(s, st(pal::PAPER));
    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!("{} ", ut.class.icon_for(theme)), bold(pal::BLUE)),
            Span::styled(ut.name.clone(), bold(pal::PAPER)),
        ]),
        Line::from(Span::styled(
            format!(
                "{}, {}",
                ut.class.label_for(theme).to_lowercase(),
                if ut.is_hard_target { "cel ciężki" } else { "cel lekki" }
            ),
            st(pal::FADED),
        )),
        Line::from(""),
    ];
    let atk = if ut.air_attack > 0 {
        format!("M {}  T {}  L {}", ut.soft_attack, ut.hard_attack, ut.air_attack)
    } else {
        format!("M {}  T {}", ut.soft_attack, ut.hard_attack)
    };
    lines.push(Line::from(vec![label("Atak"), v(atk)]));
    let def = if ut.air_defense.is_some() || ut.is_air() || ut.air_attack > 0 {
        format!("O {}  B {}  L {}", ut.defense, ut.close_defense, ut.effective_air_defense())
    } else {
        format!("O {}  B {}", ut.defense, ut.close_defense)
    };
    lines.push(Line::from(vec![label("Obrona"), v(def)]));
    lines.push(Line::from(vec![
        label("Ruch"),
        v(format!("{:<4}", ut.movement)),
        Span::styled("zasięg ", st(pal::FADED)),
        v(format!("{:<4}", ut.range)),
        Span::styled("wzrok ", st(pal::FADED)),
        v(ut.spotting.to_string()),
    ]));
    let mut supply = vec![label("Inicjatywa"), v(format!("{:<4}", ut.initiative)), Span::styled("amunicja ", st(pal::FADED)), v(ut.ammo.to_string())];
    if ut.fuel > 0 {
        supply.push(Span::styled("  paliwo ", st(pal::FADED)));
        supply.push(v(ut.fuel.to_string()));
    }
    lines.push(Line::from(supply));
    let mut traits = Vec::new();
    if ut.aura_bonus > 0 {
        traits.push(format!("✦ aura +{}", ut.aura_bonus));
    }
    if ut.is_engineer {
        traits.push("⛏ saperzy".to_string());
    }
    if ut.has_recon_move() {
        traits.push("⌖ zwiad".to_string());
    }
    if ut.is_carrier {
        traits.push("lotniskowiec".to_string());
    } else if ut.carrier_capable {
        traits.push("pokładowy".to_string());
    }
    if !traits.is_empty() {
        lines.push(Line::from(vec![label("Cechy"), Span::styled(traits.join(", "), st(pal::BLUE))]));
    }
    if !ut.description.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(ut.description.clone(), st(pal::FADED))));
    }
    lines
}

/// Popup frame: a bordered sheet; `raise_sheet` then lifts it off the table.
pub(super) fn modal_block(title: &str) -> Block<'static> {
    Block::default()
        .title(Span::styled(format!(" {} ", title), bold(pal::PAPER)))
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(st(pal::BEVEL_LIGHT))
        .style(Style::default().bg(pal::TABLE))
        .padding(ratatui::widgets::Padding::new(2, 2, 1, 1))
}

/// Lifts the already-drawn `area` off the map table: its background becomes the slightly lighter
/// sheet tone, the border is bevelled (lit top edge, shaded bottom/right), the left edge carries a
/// pencil stroke in the `accent` colour that says what kind of message this is, and the sheet casts
/// a shadow onto the table.
pub(super) fn raise_sheet(buf: &mut Buffer, area: Rect, accent: Color) {
    let bounds = buf.area;
    let area = area.intersection(bounds);
    if area.width < 2 || area.height < 2 {
        return;
    }
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, y)];
            let bg = cell.bg;
            if bg == pal::TABLE || bg == Color::Reset {
                cell.set_bg(pal::SHEET);
            } else if bg == pal::ROW_SEL {
                cell.set_bg(pal::SHEET_SEL);
            }
        }
    }
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let on_edge = y == area.top() || y == area.bottom() - 1 || x == area.left() || x == area.right() - 1;
            if !on_edge {
                continue;
            }
            let cell = &mut buf[(x, y)];
            if !is_box_glyph(cell.symbol()) {
                continue;
            }
            if x == area.left() && y != area.top() && y != area.bottom() - 1 {
                cell.set_symbol("▌");
                cell.set_fg(shade(accent, 0.85));
            } else if y == area.top() {
                cell.set_fg(pal::BEVEL_LIGHT);
            } else {
                cell.set_fg(pal::BEVEL_DARK);
            }
        }
    }
    // Shadow on the table: one column to the right, one row below, offset by one cell.
    let mut shadow = |x: u16, y: u16| {
        if x < bounds.right() && y < bounds.bottom() {
            let cell = &mut buf[(x, y)];
            cell.set_bg(pal::SHADOW);
            cell.set_fg(pal::RULE);
        }
    };
    for y in area.top() + 1..=area.bottom() {
        shadow(area.right(), y);
    }
    for x in area.left() + 1..=area.right() {
        shadow(x, area.bottom());
    }
}

/// A `w × h` rect centred in `area` (shrunk to fit small terminals).
pub(super) fn centered_fixed(w: u16, h: u16, area: Rect) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    }
}

/// A row of keyboard keys rendered as raised keycaps: the key face (solid chip) on the first line
/// and its darker side wall (`▀` half blocks) on the second, followed by what the key does.
pub(super) fn keycaps(keys: &[(&str, &str, Color)]) -> Vec<Line<'static>> {
    let mut face: Vec<Span<'static>> = vec![Span::raw(" ")];
    let mut side: Vec<Span<'static>> = vec![Span::raw(" ")];
    for (i, (key, what, col)) in keys.iter().enumerate() {
        if i > 0 {
            face.push(Span::raw("      "));
            side.push(Span::raw("      "));
        }
        let cap = format!(" {} ", key);
        let n = cols(&cap);
        face.push(Span::styled(cap, bold(pal::TABLE).bg(*col)));
        side.push(Span::styled("▀".repeat(n), Style::default().fg(shade(*col, 0.5))));
        let label = format!("  {}", what);
        side.push(Span::raw(" ".repeat(cols(&label))));
        face.push(Span::styled(label, bold(pal::PAPER)));
    }
    vec![Line::from(face), Line::from(side)]
}

/// Pre-battle briefing: an operations order sheet lying on the map table. Numbered paragraphs
/// (situation, task, conditions, background) follow the order format; in graphics mode the campaign
/// illustration is pinned to the sheet beside the text.
pub(super) fn draw_briefing(frame: &mut Frame, app: &App, gfx: &mut GfxRenderer) {
    let screen = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(pal::TABLE)), screen);
    let Some(camp) = app.current_campaign() else {
        return;
    };
    let sc_idx = app.current_scenario_idx();
    let Some(sc) = camp.scenarios.get(sc_idx) else {
        return;
    };
    let theme = sc.theme.unwrap_or(camp.meta.theme);
    let prog = app.progress.as_ref();
    let prestige = prog.map(|p| p.prestige).unwrap_or(sc.player_prestige);

    // The sheet: centred, leaving the table visible around it (and room for its shadow).
    let sheet = centered_fixed(screen.width.saturating_sub(6).min(116), screen.height.saturating_sub(3), screen);
    frame.render_widget(Clear, sheet);
    frame.render_widget(modal_block(""), sheet);
    let inner = Rect {
        x: sheet.x + 3,
        y: sheet.y + 1,
        width: sheet.width.saturating_sub(6),
        height: sheet.height.saturating_sub(3),
    };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(6), Constraint::Length(4)])
        .split(inner);

    // Order heading.
    let w = rows[0].width as usize;
    let right = format!("Odprawa {} z {}", sc_idx + 1, camp.scenarios.len());
    let left = fit(&format!("Sztab kampanii: {}", camp.meta.name), w.saturating_sub(cols(&right) + 2));
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(left, st(pal::FADED)),
                Span::styled(format!("  {}", right), st(pal::FADED)),
            ]),
            Line::from(Span::styled(format!("Rozkaz operacyjny: {}", sc.name), bold(pal::PAPER))),
            Line::from(Span::styled(fit(&format!("{}, {}", sc.date, sc.location), w).trim_end().to_string(), st(pal::FADED))),
        ])
        .block(Block::default().borders(Borders::BOTTOM).border_style(st(pal::RULE))),
        rows[0],
    );

    // Body: text column (≤ 78 characters for comfortable reading) and a side column.
    let body = Rect { y: rows[1].y + 1, height: rows[1].height.saturating_sub(1), ..rows[1] };
    let text_w = (body.width * 58 / 100).min(80);
    let side = Rect {
        x: body.x + text_w + 3,
        width: body.width.saturating_sub(text_w + 3),
        ..body
    };
    let text = Rect { width: text_w, ..body };
    let para = |n: u8, title: &str| Line::from(Span::styled(format!("{}. {}", n, title), bold(pal::PAPER)));

    let mut left_lines = vec![para(1, "Sytuacja"), Line::from(Span::styled(sc.briefing.clone(), st(pal::PAPER))), Line::from("")];
    left_lines.push(para(2, "Zadanie"));
    let victory: Vec<_> = sc.objectives.iter().filter(|o| o.is_victory_hex).collect();
    if victory.is_empty() {
        left_lines.push(Line::from(Span::styled("Rozbić siły przeciwnika.", st(pal::PAPER))));
    } else {
        left_lines.push(Line::from(Span::styled("Zdobyć i utrzymać:", st(pal::PAPER))));
    }
    for o in &victory {
        let bonus = format!("+{} prestiżu", o.prestige_bonus);
        let name_w = (text_w as usize).saturating_sub(4 + cols(&bonus) + 1);
        left_lines.push(Line::from(vec![
            Span::styled("  ★ ", st(pal::BRASS)),
            Span::styled(fit(&o.name, name_w), st(pal::PAPER)),
            Span::styled(format!(" {}", bonus), st(pal::BRASS)),
        ]));
    }
    frame.render_widget(Paragraph::new(left_lines).wrap(Wrap { trim: false }), text);

    // Side column: pinned illustration (graphics mode), then conditions and background.
    let mut side_rest = side;
    let mut picture: Option<Rect> = None;
    if app.pixel_mode && side.width >= 24 && side.height >= 18 {
        let (fw, fh) = gfx.font_size();
        let pic_h = ((side.width as u32 * fw.max(1) as u32 * 9 / 16) / fh.max(1) as u32) as u16;
        let pic_h = pic_h.clamp(6, side.height / 2);
        picture = Some(Rect { height: pic_h, ..side });
        side_rest = Rect { y: side.y + pic_h + 1, height: side.height.saturating_sub(pic_h + 1), ..side };
    }
    let cond = |label: &str, value: Vec<Span<'static>>| {
        let mut spans = vec![Span::styled(format!("{:<10}", label), st(pal::FADED))];
        spans.extend(value);
        Line::from(spans)
    };
    let pid = &camp.meta.player_faction.id;
    let core_n = prog.map(|p| p.core_army.len()).unwrap_or(0);
    let own = if sc.deploy_core_army && core_n > 0 {
        core_n + sc.units.iter().filter(|u| u.faction == *pid && !u.is_core).count()
    } else {
        sc.units.iter().filter(|u| u.faction == *pid).count()
    };
    let enemy = sc.units.iter().filter(|u| u.faction != *pid).count();
    let own_r = sc.reinforcements.iter().filter(|r| r.faction == *pid).count();
    let enemy_r = sc.reinforcements.len() - own_r;
    let difficulty = app.progress.as_ref().map(|p| p.difficulty).unwrap_or_default();
    let turns = difficulty.turns(sc.max_turns);
    let major = difficulty.turns(sc.major_victory_turns).min(turns);
    let mut side_lines = vec![
        para(3, "Warunki"),
        cond("Czas", vec![
            Span::styled(format!("{} tur", turns), bold(pal::PAPER)),
            Span::styled(format!(", wielkie zwycięstwo do tury {}", major), st(pal::FADED)),
        ]),
        cond("Poziom", vec![Span::styled(difficulty.label().to_string(), st(pal::PAPER))]),
        cond("Pogoda", vec![Span::styled(format!("{}{}", sc.weather.icon_for(theme), sc.weather.label_for(theme)), st(pal::PAPER))]),
        cond("Siły", vec![
            Span::styled(own.to_string(), bold(pal::BLUE)),
            Span::styled(" własnych, ", st(pal::FADED)),
            Span::styled(enemy.to_string(), bold(pal::RED)),
            Span::styled(" wroga", st(pal::FADED)),
        ]),
    ];
    if own_r + enemy_r > 0 {
        side_lines.push(cond("Posiłki", vec![
            Span::styled(own_r.to_string(), bold(pal::BLUE)),
            Span::styled(" własnych, ", st(pal::FADED)),
            Span::styled(enemy_r.to_string(), bold(pal::RED)),
            Span::styled(" wroga", st(pal::FADED)),
        ]));
    }
    side_lines.push(cond("Wróg", vec![Span::styled(format!("dowodzi AI {}", app.ai_kind.label()), st(pal::PAPER))]));
    side_lines.push(cond("Prestiż", vec![
        Span::styled(prestige.to_string(), bold(pal::BRASS)),
        Span::styled(format!(", +{} na turę", sc.prestige_per_turn), st(pal::FADED)),
    ]));
    if !sc.deploy_core_army {
        side_lines.push(Line::from(Span::styled("Armia rdzeniowa zostaje w odwodzie.", st(pal::FADED))));
    }
    if !sc.historical_note.is_empty() {
        side_lines.push(Line::from(""));
        side_lines.push(para(4, "Tło historyczne"));
        side_lines.push(Line::from(Span::styled(sc.historical_note.clone(), st(pal::FADED))));
    }
    frame.render_widget(Paragraph::new(side_lines).wrap(Wrap { trim: false }), side_rest);

    // Signature line with the one action that matters, as raised keys.
    let back = if prog.map(|p| p.scenario_idx > 0).unwrap_or(false) { "Wróć do Sztabu" } else { "Wróć do menu" };
    action_bar(
        frame,
        app,
        rows[2],
        &[("Enter", "Rozpocznij bitwę", pal::BLUE), ("Esc", back, pal::FADED), ("?", "Podręcznik", pal::FADED)],
    );

    raise_sheet(frame.buffer_mut(), sheet, pal::BLUE);

    // The picture goes on last so re-inking the sheet never touches the image cells.
    if let Some(pic) = picture {
        if gfx.ensure_briefing_picture(pic, &camp.meta.id) {
            if let Some(proto) = gfx.brief_picture_proto.as_mut() {
                frame.render_stateful_widget(StatefulImage::default(), pic, proto);
            }
        }
    }
}

/// Wraps `text` into lines of at most `width` columns (whole words where possible).
fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cols(&cur) + 1 + cols(word) > width {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Start of a new campaign: an order-style sheet like the briefing, with the campaign's
/// introduction for its commander on the left and the two choices — difficulty and opponent —
/// on the right. Option rows are clickable; the focused list carries the blue heading.
pub(super) fn draw_campaign_setup(frame: &mut Frame, app: &App, gfx: &mut GfxRenderer) {
    use crate::ai::AiKind;
    use crate::game::Difficulty;
    let screen = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(pal::TABLE)), screen);
    let Some(camp) = app.campaigns.get(app.setup_campaign) else {
        return;
    };
    let sheet = centered_fixed(screen.width.saturating_sub(6).min(116), screen.height.saturating_sub(3), screen);
    frame.render_widget(Clear, sheet);
    frame.render_widget(modal_block(""), sheet);
    let inner = Rect {
        x: sheet.x + 3,
        y: sheet.y + 1,
        width: sheet.width.saturating_sub(6),
        height: sheet.height.saturating_sub(3),
    };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(6), Constraint::Length(4)])
        .split(inner);

    let w = rows[0].width as usize;
    let right = camp.meta.years.clone();
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(fit("Nowa kampania", w.saturating_sub(cols(&right) + 2)), st(pal::FADED)),
                Span::styled(format!("  {}", right), st(pal::FADED)),
            ]),
            Line::from(Span::styled(camp.meta.name.clone(), bold(pal::PAPER))),
            Line::from(vec![
                Span::styled("Dowodzisz: ", st(pal::FADED)),
                Span::styled(camp.meta.player_faction.name.clone(), bold(parse_color(&camp.meta.player_faction.color))),
                Span::styled("   przeciwnik: ", st(pal::FADED)),
                Span::styled(camp.meta.enemy_faction.name.clone(), bold(parse_color(&camp.meta.enemy_faction.color))),
            ]),
        ])
        .block(Block::default().borders(Borders::BOTTOM).border_style(st(pal::RULE))),
        rows[0],
    );

    // Body: the introduction (≤ 78 columns) and the choices.
    let body = Rect { y: rows[1].y + 1, height: rows[1].height.saturating_sub(1), ..rows[1] };
    let text_w = (body.width * 56 / 100).min(78);
    let text = Rect { width: text_w, ..body };
    let side = Rect { x: body.x + text_w + 3, width: body.width.saturating_sub(text_w + 3), ..body };
    let intro = if camp.meta.intro.is_empty() { camp.meta.description.clone() } else { camp.meta.intro.clone() };
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled("Do dowódcy", bold(pal::PAPER))),
            Line::from(Span::styled(intro, st(pal::PAPER))),
            Line::from(""),
            Line::from(Span::styled(
                format!("{} bitew w kampanii; wynik każdej decyduje o dalszej drodze.", camp.scenarios.len()),
                st(pal::FADED),
            )),
        ])
        .wrap(Wrap { trim: false }),
        text,
    );

    // Side column: pinned picture (graphics mode), then the two lists.
    let mut list_area = side;
    let mut picture: Option<Rect> = None;
    if app.pixel_mode && side.width >= 24 && side.height >= 30 {
        let (fw, fh) = gfx.font_size();
        let pic_h = ((side.width as u32 * fw.max(1) as u32 * 9 / 16) / fh.max(1) as u32) as u16;
        let pic_h = pic_h.clamp(5, side.height / 3);
        picture = Some(Rect { height: pic_h, ..side });
        list_area = Rect { y: side.y + pic_h + 1, height: side.height.saturating_sub(pic_h + 1), ..side };
    }
    let sw = list_area.width as usize;
    let mut lines: Vec<Line> = Vec::new();
    let mut hits: Vec<(usize, usize, KeyCode)> = Vec::new(); // first line, line count, key
    let list = |lines: &mut Vec<Line<'static>>,
                    hits: &mut Vec<(usize, usize, KeyCode)>,
                    title: &str,
                    focused: bool,
                    options: Vec<(char, &str, String, bool)>| {
        lines.push(Line::from(Span::styled(
            title.to_string(),
            if focused { bold(pal::BLUE) } else { bold(pal::PAPER) },
        )));
        for (key, label, describe, selected) in options {
            let start = lines.len();
            let bg = Style::default().bg(if selected { pal::ROW_SEL } else { pal::TABLE });
            lines.push(
                Line::from(vec![
                    Span::styled(if selected { "▌" } else { " " }, st(pal::BLUE)),
                    Span::styled(format!(" {} ", key), bold(if selected { pal::BLUE } else { pal::FADED })),
                    Span::styled(fit(label, sw.saturating_sub(4)), if selected { bold(pal::PAPER) } else { st(pal::PAPER) }),
                ])
                .style(bg),
            );
            for d in wrap_words(&describe, sw.saturating_sub(4)) {
                lines.push(Line::from(vec![Span::raw("    "), Span::styled(fit(&d, sw.saturating_sub(4)), st(pal::FADED))]).style(bg));
            }
            hits.push((start, lines.len() - start, KeyCode::Char(key)));
        }
        lines.push(Line::from(""));
    };
    list(
        &mut lines,
        &mut hits,
        "Poziom trudności",
        app.setup_focus == 0,
        Difficulty::ALL
            .iter()
            .enumerate()
            .map(|(i, d)| (char::from(b'1' + i as u8), d.label(), d.describe().to_string(), *d == app.setup_difficulty))
            .collect(),
    );
    list(
        &mut lines,
        &mut hits,
        "Przeciwnik",
        app.setup_focus == 1,
        AiKind::ALL
            .iter()
            .map(|k| {
                let key = match k {
                    AiKind::Basic => 'p',
                    AiKind::Tactical => 't',
                    AiKind::Llm => 'l',
                };
                let label = match k {
                    AiKind::Basic => "Prosty",
                    AiKind::Tactical => "Taktyczny",
                    AiKind::Llm => "Dowódca LLM",
                };
                (key, label, k.describe().to_string(), *k == app.setup_ai)
            })
            .collect(),
    );
    lines.push(Line::from(vec![
        Span::styled("↑↓", bold(pal::PAPER)),
        Span::styled(" wybór   ", st(pal::FADED)),
        Span::styled("←→", bold(pal::PAPER)),
        Span::styled(" zmiana listy", st(pal::FADED)),
    ]));
    for (first, count, code) in hits {
        let y = list_area.y + first as u16;
        if y + count as u16 <= list_area.bottom() {
            app.buttons.borrow_mut().push((Rect { x: list_area.x, y, width: list_area.width, height: count as u16 }, code));
        }
    }
    frame.render_widget(Paragraph::new(lines), list_area);

    action_bar(
        frame,
        app,
        rows[2],
        &[("Enter", "Rozpocznij kampanię", pal::BLUE), ("Esc", "Wróć do menu", pal::FADED), ("?", "Podręcznik", pal::FADED)],
    );
    raise_sheet(frame.buffer_mut(), sheet, pal::BLUE);
    if let Some(pic) = picture {
        if gfx.ensure_briefing_picture(pic, &camp.meta.id) {
            if let Some(proto) = gfx.brief_picture_proto.as_mut() {
                frame.render_stateful_widget(StatefulImage::default(), pic, proto);
            }
        }
    }
}

/// Battle result dispatch shown over the final map.
pub(super) fn draw_scenario_end(frame: &mut Frame, app: &App) {
    let Some(g) = &app.game else { return };
    let (headline, accent, bonus) = match g.outcome {
        ScenarioOutcome::MajorVictory => ("Wielkie zwycięstwo", pal::BRASS, 150),
        ScenarioOutcome::MinorVictory => ("Zwycięstwo", pal::BLUE, 80),
        ScenarioOutcome::Defeat => ("Porażka", pal::RED, 0),
        ScenarioOutcome::Ongoing => ("", pal::RULE, 0),
    };
    let has_next = g.next_scenario_index().is_some();
    let won = matches!(g.outcome, ScenarioOutcome::MajorVictory | ScenarioOutcome::MinorVictory);
    let verdict = match g.outcome {
        ScenarioOutcome::MajorVictory => "Zadanie wykonane przed terminem wielkiego zwycięstwa.",
        ScenarioOutcome::MinorVictory => "Zadanie wykonane po terminie wielkiego zwycięstwa.",
        _ if g.units.iter().any(|u| u.side == Side::Player && u.strength > 0) => {
            "Nie zdobyto celów w wyznaczonym czasie."
        }
        _ => "Wszystkie oddziały zostały rozbite.",
    };

    let area = centered_fixed(70, 20, frame.area());
    begin_sheet(app);
    frame.render_widget(Clear, area);
    let block = modal_block("Meldunek po bitwie");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    bevel(frame.buffer_mut(), area);

    let row = |label: &str, value: String, col: Color| {
        Line::from(vec![
            Span::styled(format!("{:<18}", label), st(pal::FADED)),
            Span::styled(value, bold(col)),
        ])
    };
    let mut lines = vec![
        Line::from(""),
        Line::from(Span::styled(headline, bold(accent))),
        Line::from(Span::styled(verdict, st(pal::PAPER))),
        Line::from(""),
        row("Bitwa", format!("{}, {}", g.scenario.name, g.scenario.date), pal::PAPER),
        row("Tura", format!("{} z {}", g.turn.min(g.max_turns), g.max_turns), pal::PAPER),
        row(
            "Prestiż",
            if bonus > 0 {
                format!("{} + {} premii = {}", g.player_prestige, bonus, g.player_prestige + bonus)
            } else {
                g.player_prestige.to_string()
            },
            pal::BRASS,
        ),
        row("Ocalały rdzeń", format!("{} oddziałów", g.player_core_count()), pal::PAPER),
    ];
    if !g.scenario.historical_note.is_empty() && inner.height > 14 {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(g.scenario.historical_note.clone(), st(pal::FADED))));
    }
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(4)])
        .split(inner);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), parts[0]);

    let keys: Vec<(&str, &str, Color)> = if won && has_next {
        vec![("Enter", "Do Sztabu", accent), ("r", "Powtórz bitwę", pal::FADED)]
    } else if won {
        vec![("Enter", "Kampania ukończona, wróć do menu", accent)]
    } else {
        vec![("r", "Powtórz bitwę", pal::BLUE), ("Enter", "Wróć do menu", pal::FADED)]
    };
    action_bar(frame, app, parts[1], &keys);
    raise_sheet(frame.buffer_mut(), area, accent);
}

#[cfg(test)]
mod width_tests {
    use super::*;

    #[test]
    fn fit_and_pad_count_columns_not_characters() {
        // ⚓ takes two columns, Polish letters one.
        assert_eq!(cols("⚓"), 2);
        assert_eq!(cols(&fit("⚓ Pentera kartagińska", 12)), 12);
        assert_eq!(cols(&fit("Łódź", 8)), 8);
        assert_eq!(cols(&pad("🛡  Obrona", 22)), 22);
        assert_eq!(cols(&pad_left("+150 prestiżu", 16)), 16);
        // An ellipsis never leaves half of a wide symbol behind.
        assert_eq!(cols(&fit("⚓⚓⚓⚓", 4)), 4);
    }

    #[test]
    fn icon_cell_is_three_columns_with_a_space() {
        for c in ['♟', '⚓', '✹', '▣', '♞'] {
            let cell = icon_cell(c);
            assert_eq!(cols(&cell), 3, "{:?}", cell);
            assert!(cell.contains(' '));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::data::load_all_campaigns;
    use crate::game::CoreUnit;
    use crate::gfx::{GfxRenderer, GraphicsArg};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    use std::path::Path;

    fn make_app() -> App {
        let campaigns = load_all_campaigns(Path::new("campaigns")).expect("campaigns load");
        App::new(campaigns, false, false, (8, 16), "Halfblocks")
    }

    fn render(app: &mut App, w: u16, h: u16) -> String {
        let mut gfx = GfxRenderer::init(GraphicsArg::ForceText);
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| crate::ui::draw(f, app, &mut gfx)).unwrap();
        let buf = term.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..h {
            for x in 0..w {
                out.push_str(buf[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    fn hq_app() -> App {
        let mut app = make_app();
        let idx = app.campaigns.iter().position(|c| c.meta.id == "napoleonic").unwrap_or(0);
        app.selected_campaign = idx;
        app.start_new_campaign(idx);
        let camp = app.campaigns[idx].clone();
        let gs = crate::game::GameState::new(camp, 0, None);
        let mut core: Vec<CoreUnit> = gs.extract_core_army();
        if let Some(first) = core.first_mut() {
            first.strength = 12;
            first.experience = 320;
            first.heroes = vec![crate::game::HeroKind::Attack];
        }
        if let Some(u) = core.get_mut(1) {
            u.strength = 3;
        }
        let p = app.progress.as_mut().unwrap();
        p.core_army = core;
        p.scenario_idx = 1;
        app.screen = crate::app::Screen::CampaignHQ;
        app.hq_unit_idx = 1;
        app
    }

    /// The campaign start window renders at every size, for every campaign, and its flow sets
    /// the chosen difficulty and opponent; the briefing then shows the adjusted limit.
    #[test]
    fn campaign_setup_window() {
        use crate::game::Difficulty;
        for &(w, h) in &[(60, 18), (80, 24), (120, 40), (200, 60)] {
            let mut app = make_app();
            for idx in 0..app.campaigns.len() {
                app.open_campaign_setup(idx);
                for f in 0..2 {
                    app.setup_focus = f;
                    render(&mut app, w, h);
                }
            }
        }
        let mut app = make_app();
        app.open_campaign_setup(0);
        assert_eq!(app.screen, crate::app::Screen::CampaignSetup);
        app.start_campaign_with(0, Difficulty::Easy, crate::ai::AiKind::Basic);
        assert_eq!(app.screen, crate::app::Screen::Briefing);
        let p = app.progress.as_ref().unwrap();
        assert_eq!(p.difficulty, Difficulty::Easy);
        assert_eq!(p.ai.as_deref(), Some(crate::ai::AiKind::Basic.id()));
        let base = app.campaigns[0].scenarios[0].max_turns;
        let shown = render(&mut app, 140, 45);
        assert!(shown.contains(&format!("{} tur", Difficulty::Easy.turns(base))), "{}", shown);
        app.launch_current_battle();
        assert_eq!(app.game.as_ref().unwrap().max_turns, Difficulty::Easy.turns(base));
    }

    /// Prints the start window (`cargo test print_campaign_setup -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn print_campaign_setup() {
        let mut app = make_app();
        let idx = app.campaigns.iter().position(|c| c.meta.id == "crimean").unwrap_or(0);
        app.open_campaign_setup(idx);
        print!("{}", render(&mut app, 140, 42));
    }

    /// Main Menu and Campaign HQ must render without panicking at small and large terminal sizes.
    #[test]
    fn menu_and_hq_render_at_various_sizes() {
        for &(w, h) in &[(60, 18), (80, 24), (120, 40), (200, 60)] {
            let mut app = make_app();
            for sel in 0..app.campaigns.len() {
                app.selected_campaign = sel;
                render(&mut app, w, h);
            }
            let mut hq = hq_app();
            for mode in [HqMode::Roster, HqMode::Upgrade, HqMode::Purchase, HqMode::Transport] {
                hq.hq_mode = mode;
                render(&mut hq, w, h);
            }
            hq.screen = crate::app::Screen::Briefing;
            render(&mut hq, w, h);
            hq.launch_current_battle();
            hq.confirm_dialog = Some(crate::app::ConfirmAction::LeaveScenario);
            render(&mut hq, w, h);
            hq.confirm_dialog = None;
            for outcome in [ScenarioOutcome::MajorVictory, ScenarioOutcome::MinorVictory, ScenarioOutcome::Defeat] {
                hq.game.as_mut().unwrap().outcome = outcome;
                hq.screen = crate::app::Screen::ScenarioEnd;
                render(&mut hq, w, h);
            }
            for screen in [crate::app::Screen::PurchaseModal, crate::app::Screen::HelpModal] {
                hq.screen = screen;
                render(&mut hq, w, h);
            }
            // The Handbook over every screen it can be opened from, on every chapter, scrolled.
            for from in [crate::app::Screen::MainMenu, crate::app::Screen::CampaignHQ, crate::app::Screen::Briefing] {
                hq.screen = from;
                hq.open_help();
                for page in 0..crate::app::HELP_CHAPTERS {
                    hq.set_help_page(page);
                    render(&mut hq, w, h);
                    hq.scroll_help(1000);
                    render(&mut hq, w, h);
                }
                hq.close_help();
                assert_eq!(hq.screen, from);
            }
        }
    }

    /// Lists mixing narrow (♟) and wide (⚓) class icons keep every column aligned: every unit name
    /// starts in the same terminal column.
    #[test]
    fn lists_with_wide_icons_stay_aligned() {
        use crate::app::DebugWindow;
        let campaigns = load_all_campaigns(Path::new("campaigns")).expect("campaigns load");
        let mut checked_wide = 0;
        for (ci, camp) in campaigns.iter().enumerate() {
            if !camp.unit_list.iter().any(|u| cols(&u.class.icon_for(camp.meta.theme).to_string()) > 1) {
                continue;
            }
            let mut app = App::new(campaigns.clone(), false, false, (8, 16), "Halfblocks");
            for sc in 0..camp.scenarios.len() {
                for w in [DebugWindow::HqPurchase, DebugWindow::Purchase] {
                    if app.open_debug_window(w, ci, Some(sc)).is_err() {
                        continue;
                    }
                    let mut gfx = GfxRenderer::init(GraphicsArg::ForceText);
                    let mut term = Terminal::new(TestBackend::new(140, 60)).unwrap();
                    term.draw(|f| crate::ui::draw(f, &mut app, &mut gfx)).unwrap();
                    let buf = term.backend().buffer().clone();
                    let Some(hit) = app.pick_list.get() else { continue };
                    let rows = hit.rows.y..hit.rows.y + hit.rows.height;
                    let xs = hit.rows.x..hit.rows.x + hit.rows.width;
                    if !rows.clone().any(|y| xs.clone().any(|x| cols(buf[(x, y)].symbol()) > 1)) {
                        continue;
                    }
                    checked_wide += 1;
                    // Unit names start in one column (a shifted row would also be clipped on the right).
                    let starts: Vec<u16> = rows
                        .filter_map(|y| {
                            xs.clone().find(|&x| buf[(x, y)].symbol().chars().next().is_some_and(|c| c.is_alphabetic()))
                        })
                        .collect();
                    assert!(
                        starts.iter().all(|&e| e == starts[0]),
                        "{} bitwa {} {:?}: names start at {:?}",
                        camp.meta.id,
                        sc + 1,
                        w,
                        starts
                    );
                }
            }
        }
        assert!(checked_wide > 0, "no list with a wide icon was found to check");
    }

    /// Keycaps drawn on the topmost sheet are clickable and press their key.
    #[test]
    fn keycaps_are_clickable() {
        let mut app = hq_app();
        app.screen = crate::app::Screen::Briefing;
        render(&mut app, 120, 40);
        let (rect, code) = app.buttons.borrow()[0];
        assert_eq!(code, crossterm::event::KeyCode::Enter);
        assert!(rect.width > 5 && rect.height == 2);
        // A stray click elsewhere on the briefing must not start the battle.
        use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        let click = |col, row| MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: col, row, modifiers: KeyModifiers::NONE };
        app.handle_mouse(click(10, 10));
        assert_eq!(app.screen, crate::app::Screen::Briefing);
        app.handle_mouse(click(rect.x + 1, rect.y));
        assert_eq!(app.screen, crate::app::Screen::Playing);
        // Under a confirmation dialog only its own keys respond.
        app.confirm_dialog = Some(crate::app::ConfirmAction::LeaveScenario);
        render(&mut app, 120, 40);
        assert!(app.buttons.borrow().iter().all(|(r, _)| r.y > 10));
    }

    /// Renders `app` in text mode and saves it as a PNG (one cell = 8×16 px; glyphs drawn as small blocks).
    fn save_screen_png(app: &mut App, w: u16, h: u16, path: &str) {
        let mut gfx = GfxRenderer::init(GraphicsArg::ForceText);
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| crate::ui::draw(f, app, &mut gfx)).unwrap();
        let buf = term.backend().buffer().clone();
        let rgb = |c: Color, dflt: [u8; 3]| match c {
            Color::Rgb(r, g, b) => image::Rgba([r, g, b, 255]),
            _ => image::Rgba([dflt[0], dflt[1], dflt[2], 255]),
        };
        let mut img = image::RgbaImage::new(w as u32 * 8, h as u32 * 16);
        for y in 0..h {
            for x in 0..w {
                let cell = &buf[(x, y)];
                let bg = rgb(cell.bg, [0, 0, 0]);
                let fg = rgb(cell.fg, [200, 200, 200]);
                let sym = cell.symbol();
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
        img.save(path).unwrap();
    }

    /// Saves the redesigned screens and popups as PNGs for visual review:
    /// `BLITZ_PREVIEW_DIR=/tmp/x cargo test screens_png -- --ignored`.
    #[test]
    #[ignore]
    fn screens_png() {
        use crate::app::{ConfirmAction, Screen};
        let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
        let mut app = hq_app();
        app.screen = Screen::Briefing;
        // Graphics-mode layout with the pinned picture (rendered by the half-block protocol here).
        app.pixel_mode = true;
        save_screen_png(&mut app, 120, 40, &format!("{}/briefing_gfx.png", dir));
        app.pixel_mode = false;
        save_screen_png(&mut app, 120, 40, &format!("{}/briefing.png", dir));
        println!("{}", render(&mut app, 120, 40));
        save_screen_png(&mut app, 80, 24, &format!("{}/briefing_small.png", dir));

        let mut menu = make_app();
        menu.selected_campaign = 2;
        save_screen_png(&mut menu, 120, 40, &format!("{}/main_menu.png", dir));
        let mut hq = hq_app();
        save_screen_png(&mut hq, 120, 40, &format!("{}/hq.png", dir));
        menu.confirm_dialog = Some(ConfirmAction::QuitApp);
        save_screen_png(&mut menu, 120, 40, &format!("{}/confirm_quit.png", dir));

        app.launch_current_battle();
        if let Some(g) = app.game.as_mut() {
            g.deployment_phase = false;
        }
        // Battle screen with a selected player unit under the cursor.
        app.screen = Screen::Playing;
        if let Some(u) = app.game.as_ref().unwrap().units.iter().find(|u| u.side == Side::Player) {
            app.cursor = u.pos;
            app.selected_unit_id = Some(u.id);
        }
        save_screen_png(&mut app, 140, 44, &format!("{}/battle.png", dir));
        println!("{}", render(&mut app, 140, 44));
        app.selected_unit_id = None;
        app.confirm_dialog = Some(ConfirmAction::LeaveScenario);
        save_screen_png(&mut app, 120, 40, &format!("{}/confirm_leave.png", dir));
        println!("{}", render(&mut app, 120, 40));
        app.confirm_dialog = None;

        let g = app.game.as_ref().unwrap();
        app.purchase_deploy_hex = g.available_deploy_hexes(Side::Player).first().copied();
        app.screen = Screen::PurchaseModal;
        save_screen_png(&mut app, 120, 40, &format!("{}/purchase.png", dir));
        println!("{}", render(&mut app, 120, 40));

        let g = app.game.as_ref().unwrap();
        app.upgrade_unit_id = g
            .units
            .iter()
            .filter(|u| u.side == Side::Player)
            .map(|u| u.id)
            .find(|&id| !g.upgrade_options(id).is_empty());
        app.screen = Screen::UpgradeModal;
        save_screen_png(&mut app, 120, 40, &format!("{}/upgrade.png", dir));
        println!("{}", render(&mut app, 120, 40));

        app.open_help();
        app.set_help_page(1);
        save_screen_png(&mut app, 120, 40, &format!("{}/help.png", dir));
        println!("{}", render(&mut app, 120, 40));
        app.set_help_page(3);
        save_screen_png(&mut app, 80, 24, &format!("{}/help_small.png", dir));
        println!("{}", render(&mut app, 80, 24));
        app.close_help();

        hq.hq_mode = HqMode::Purchase;
        save_screen_png(&mut hq, 120, 40, &format!("{}/hq_purchase.png", dir));
        println!("{}", render(&mut hq, 120, 40));
        hq.hq_mode = HqMode::Upgrade;
        println!("{}", render(&mut hq, 120, 40));
        hq.hq_mode = HqMode::Transport;
        println!("{}", render(&mut hq, 120, 40));
        hq.hq_mode = HqMode::Roster;
        println!("{}", render(&mut hq, 80, 24));
        save_screen_png(&mut hq, 120, 40, &format!("{}/hq_roster.png", dir));
        println!("{}", render(&mut hq, 120, 40));
        hq.confirm_dialog = Some(ConfirmAction::DisbandUnit);
        println!("{}", render(&mut hq, 120, 40));
        hq.confirm_dialog = None;

        app.game.as_mut().unwrap().outcome = ScenarioOutcome::MajorVictory;
        app.screen = Screen::ScenarioEnd;
        save_screen_png(&mut app, 120, 40, &format!("{}/end_major.png", dir));
        println!("{}", render(&mut app, 120, 40));
        app.game.as_mut().unwrap().outcome = ScenarioOutcome::Defeat;
        save_screen_png(&mut app, 120, 40, &format!("{}/end_defeat.png", dir));
    }

    /// Prints the screens as plain text for visual review: `cargo test print_menu_preview -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn print_menu_preview() {
        let mut app = make_app();
        app.selected_campaign = 4;
        println!("{}", render(&mut app, 120, 40));
        let mut hq = hq_app();
        println!("{}", render(&mut hq, 120, 36));
        hq.hq_mode = HqMode::Upgrade;
        println!("{}", render(&mut hq, 120, 36));
        app.selected_campaign = 9;
        println!("{}", render(&mut app, 80, 24));
        hq.hq_mode = HqMode::Roster;
        println!("{}", render(&mut hq, 80, 24));
    }
}
