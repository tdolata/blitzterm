use crate::app::{App, ConfirmAction, HqMode, Screen, MAX_CORE_UNITS};
use crate::data::{CampaignTheme, TerrainType, UnitClass};
use crate::game::{overstrength_step_cost, GameState, ScenarioOutcome, Side};
use crate::gfx::GfxRenderer;
use crate::hex::Hex;
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::StatefulImage;

pub fn draw(frame: &mut Frame, app: &mut App, gfx: &mut GfxRenderer) {
    match app.screen {
        Screen::MainMenu => draw_main_menu(frame, app, gfx),
        Screen::CampaignHQ => draw_campaign_hq(frame, app),
        Screen::Briefing => draw_briefing(frame, app),
        Screen::Playing => draw_playing(frame, app, gfx),
        Screen::PurchaseModal => {
            draw_playing(frame, app, gfx);
            draw_purchase_modal(frame, app);
        }
        Screen::UpgradeModal => {
            draw_playing(frame, app, gfx);
            draw_upgrade_modal(frame, app);
        }
        Screen::HelpModal => {
            draw_playing(frame, app, gfx);
            draw_help_modal(frame, app.help_page);
        }
        Screen::ScenarioEnd => {
            draw_playing(frame, app, gfx);
            draw_scenario_end(frame, app);
        }
    }

    if let Some(action) = app.confirm_dialog {
        draw_confirm_modal(frame, action);
    }
}

fn rounded_block(title: impl Into<String>, border_color: Color) -> Block<'static> {
    Block::default()
        .title(title.into())
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
}

fn parse_color(name: &str) -> Color {
    match name.to_lowercase().as_str() {
        "blue" => Color::Rgb(110, 185, 255),
        "red" => Color::Rgb(255, 115, 115),
        "green" => Color::Rgb(110, 230, 130),
        "yellow" | "gold" => Color::Rgb(255, 220, 95),
        "cyan" => Color::Rgb(95, 225, 240),
        "magenta" => Color::Rgb(230, 135, 235),
        "white" => Color::White,
        _ => Color::White,
    }
}

fn terrain_bg_rgb(t: TerrainType, theme: CampaignTheme) -> (u8, u8, u8) {
    if theme == CampaignTheme::Space {
        return match t {
            TerrainType::Clear => (10, 14, 26),
            TerrainType::Forest => (22, 26, 36),
            TerrainType::Hill => (34, 22, 52),
            TerrainType::Mountain => (30, 32, 40),
            TerrainType::Town => (22, 34, 52),
            TerrainType::City => (28, 40, 62),
            TerrainType::Fort => (44, 26, 52),
            TerrainType::River => (30, 18, 40),
            TerrainType::Bridge => (20, 42, 58),
            TerrainType::Swamp => (20, 40, 46),
            TerrainType::Road => (18, 30, 48),
            TerrainType::Water => (6, 8, 16),
            TerrainType::Airfield => (32, 44, 62),
        };
    }
    match t {
        TerrainType::Clear => (24, 38, 25),
        TerrainType::Forest => (14, 46, 22),
        TerrainType::Hill => (52, 44, 26),
        TerrainType::Mountain => (46, 46, 54),
        TerrainType::Town => (54, 42, 32),
        TerrainType::City => (64, 50, 38),
        TerrainType::Fort => (58, 32, 48),
        TerrainType::River => (16, 48, 86),
        TerrainType::Bridge => (62, 48, 28),
        TerrainType::Swamp => (20, 44, 42),
        TerrainType::Road => (46, 40, 30),
        TerrainType::Water => (12, 34, 68),
        TerrainType::Airfield => (48, 52, 56),
    }
}

fn terrain_fg(t: TerrainType) -> Color {
    match t {
        TerrainType::Clear => Color::Rgb(82, 115, 80),
        TerrainType::Forest => Color::Rgb(85, 200, 100),
        TerrainType::Hill => Color::Rgb(220, 190, 110),
        TerrainType::Mountain => Color::Rgb(210, 215, 225),
        TerrainType::Town => Color::Rgb(245, 205, 145),
        TerrainType::City => Color::Rgb(255, 230, 175),
        TerrainType::Fort => Color::Rgb(240, 155, 220),
        TerrainType::River => Color::Rgb(105, 195, 255),
        TerrainType::Bridge => Color::Rgb(240, 205, 125),
        TerrainType::Swamp => Color::Rgb(95, 185, 165),
        TerrainType::Road => Color::Rgb(195, 175, 130),
        TerrainType::Water => Color::Rgb(75, 155, 240),
        TerrainType::Airfield => Color::Rgb(210, 220, 235),
    }
}

fn blend_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let inv = 1.0 - t;
    (
        (a.0 as f32 * inv + b.0 as f32 * t).round().clamp(0.0, 255.0) as u8,
        (a.1 as f32 * inv + b.1 as f32 * t).round().clamp(0.0, 255.0) as u8,
        (a.2 as f32 * inv + b.2 as f32 * t).round().clamp(0.0, 255.0) as u8,
    )
}

fn dim_rgb(c: (u8, u8, u8)) -> (u8, u8, u8) {
    (c.0 / 2, c.1 / 2, c.2 / 2)
}

fn brighten_rgb(c: (u8, u8, u8), delta: u8) -> (u8, u8, u8) {
    (
        c.0.saturating_add(delta),
        c.1.saturating_add(delta),
        c.2.saturating_add(delta / 2),
    )
}

fn darken_rgb(c: (u8, u8, u8), delta: u8) -> (u8, u8, u8) {
    (
        c.0.saturating_sub(delta),
        c.1.saturating_sub(delta),
        c.2.saturating_sub(delta),
    )
}

/// Deterministic subtle RGB texture jitter per hex so terrain feels organic rather than flat.
fn hex_texture_rgb(base: (u8, u8, u8), hex: Hex) -> (u8, u8, u8) {
    let h = ((hex.col.wrapping_mul(374_761_393))
        ^ (hex.row.wrapping_mul(668_265_263))) as u32;
    let h = h.wrapping_mul(2_246_822_519);
    let d0 = ((h & 0xF) as i16 % 9) - 4;
    let d1 = (((h >> 4) & 0xF) as i16 % 9) - 4;
    let d2 = (((h >> 8) & 0xF) as i16 % 7) - 3;
    (
        (base.0 as i16 + d0).clamp(0, 255) as u8,
        (base.1 as i16 + d1).clamp(0, 255) as u8,
        (base.2 as i16 + d2).clamp(0, 255) as u8,
    )
}

fn faction_counter_bg(color_name: &str, is_core: bool, can_act: bool, is_player: bool) -> ((u8, u8, u8), (u8, u8, u8)) {
    let base = match color_name.to_lowercase().as_str() {
        "blue" => {
            if is_core {
                (22, 62, 142)
            } else {
                (40, 82, 118)
            }
        }
        "red" => (144, 28, 36),
        "green" => (26, 108, 48),
        "yellow" | "gold" => (142, 112, 22),
        _ => (72, 76, 86),
    };
    let top = if is_player && !can_act {
        blend_rgb(base, (22, 24, 30), 0.38)
    } else {
        base
    };
    let bot = darken_rgb(top, 24);
    (top, bot)
}

fn is_water_connect(t: TerrainType) -> bool {
    matches!(t, TerrainType::River | TerrainType::Water | TerrainType::Bridge)
}

fn is_road_connect(t: TerrainType) -> bool {
    matches!(
        t,
        TerrainType::Road | TerrainType::Bridge | TerrainType::Town | TerrainType::City
    )
}

fn draw_main_menu(frame: &mut Frame, app: &mut App, gfx: &mut GfxRenderer) {
    let area = frame.area();
    let header_h = if app.pixel_mode {
        (area.height / 4).clamp(8, 12)
    } else {
        7
    };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_h),
            Constraint::Min(10),
            Constraint::Length(4),
            Constraint::Length(2),
        ])
        .split(area);

    if app.pixel_mode {
        gfx.ensure_menu_banner(chunks[0]);
        if let Some(proto) = gfx.menu_banner_proto.as_mut() {
            frame.render_stateful_widget(StatefulImage::default(), chunks[0], proto);
        }
    } else {
        let title_lines = vec![
            Line::from(Span::styled(
                " ██████╗ ██╗     ██╗████████╗███████╗████████╗███████╗██████╗ ███╗   ███╗",
                Style::default().fg(Color::Rgb(255, 215, 85)).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                " ██╔══██╗██║     ██║╚══██╔══╝╚══███╔╝╚══██╔══╝██╔════╝██╔══██╗████╗ ████║",
                Style::default().fg(Color::Rgb(255, 195, 70)).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                " ██████╔╝██║     ██║   ██║     ███╔╝    ██║   █████╗  ██████╔╝██╔████╔██║",
                Style::default().fg(Color::Rgb(245, 130, 80)).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                " ██╔══██╗██║     ██║   ██║    ███╔╝     ██║   ██╔══╝  ██╔══██╗██║╚██╔╝██║",
                Style::default().fg(Color::Rgb(235, 95, 75)),
            )),
            Line::from(Span::styled(
                " ██████╔╝███████╗██║   ██║   ███████╗   ██║   ███████╗██║  ██║██║ ╚═╝ ██║",
                Style::default().fg(Color::Rgb(210, 65, 65)),
            )),
            Line::from(Span::styled(
                "   ♟ ♞ ✹ ♛  Turowa strategia operacyjna na mapie heksagonalnej  ♛ ✹ ♞ ♟",
                Style::default().fg(Color::Gray),
            )),
        ];
        let header = Paragraph::new(title_lines).alignment(Alignment::Center);
        frame.render_widget(header, chunks[0]);
    }

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(chunks[1]);

    let items: Vec<ListItem> = if app.campaigns.is_empty() {
        vec![ListItem::new("Brak kampanii w katalogu ./campaigns/")]
    } else {
        app.campaigns
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let marker = if i == app.selected_campaign { "◆ " } else { "  " };
                let style = if i == app.selected_campaign {
                    Style::default()
                        .fg(Color::Rgb(255, 220, 95))
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };
                ListItem::new(vec![
                    Line::from(Span::styled(
                        format!("{}{} ({})", marker, c.meta.name, c.meta.years),
                        style,
                    )),
                    Line::from(Span::styled(
                        format!("    {} • {} bitew po kolei", c.meta.era, c.scenarios.len()),
                        Style::default().fg(Color::Gray),
                    )),
                ])
            })
            .collect()
    };
    let list = List::new(items).block(rounded_block(" ⚑ Kampanie ", Color::Cyan));
    frame.render_widget(list, body[0]);

    let mut detail_lines = Vec::new();
    if let Some(camp) = app.campaigns.get(app.selected_campaign) {
        detail_lines.push(Line::from(Span::styled(
            format!("{} ({})", camp.meta.name, camp.meta.years),
            Style::default()
                .fg(Color::Rgb(255, 220, 95))
                .add_modifier(Modifier::BOLD),
        )));
        detail_lines.push(Line::from(""));
        detail_lines.push(Line::from(camp.meta.description.clone()));
        detail_lines.push(Line::from(""));
        detail_lines.push(Line::from(vec![
            Span::styled("Strona gracza: ", Style::default().fg(Color::Gray)),
            Span::styled(
                camp.meta.player_faction.name.clone(),
                Style::default()
                    .fg(parse_color(&camp.meta.player_faction.color))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("   ⚔   "),
            Span::styled(
                camp.meta.enemy_faction.name.clone(),
                Style::default()
                    .fg(parse_color(&camp.meta.enemy_faction.color))
                    .add_modifier(Modifier::BOLD),
            ),
        ]));
        detail_lines.push(Line::from(format!(
            "Historycznych typów jednostek: {}",
            camp.unit_list.len()
        )));
        detail_lines.push(Line::from(""));
        detail_lines.push(Line::from(Span::styled(
            if app.dev_mode {
                "Szlak bojowy kampanii [DEV — wybierz scenariusz: ←/→ lub 1–9]:"
            } else {
                "Szlak bojowy kampanii (rozgrywany po kolei):"
            },
            Style::default()
                .fg(if app.dev_mode { Color::LightMagenta } else { Color::Cyan })
                .add_modifier(Modifier::BOLD),
        )));
        let active_sc = if app.dev_mode { app.selected_scenario } else { 0 };
        for (i, sc) in camp.scenarios.iter().enumerate() {
            let is_active = i == active_sc;
            let prefix = if is_active { "  ★ " } else { "  ▸ " };
            detail_lines.push(Line::from(Span::styled(
                format!("{}{}. {} ({}) — {} tur", prefix, i + 1, sc.name, sc.date, sc.max_turns),
                if is_active {
                    Style::default()
                        .fg(Color::LightGreen)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Gray)
                },
            )));
        }
    }

    let details_title = if app.dev_mode {
        " ✦ Szczegóły kampanii [TRYB DEWELOPERSKI] "
    } else {
        " ✦ Szczegóły kampanii "
    };
    let details_block = rounded_block(
        details_title,
        if app.dev_mode { Color::LightMagenta } else { Color::Gray },
    );
    if app.pixel_mode && body[1].height >= 16 {
        let inner = details_block.inner(body[1]);
        frame.render_widget(details_block, body[1]);
        let preview_h = (inner.height / 2).clamp(7, 13);
        let right_split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(preview_h), Constraint::Min(6)])
            .split(inner);
        if let Some(camp) = app.campaigns.get(app.selected_campaign) {
            gfx.ensure_campaign_preview(right_split[0], &camp.meta.id, &camp.meta.era);
            if let Some(proto) = gfx.camp_preview_proto.as_mut() {
                frame.render_stateful_widget(StatefulImage::default(), right_split[0], proto);
            }
        }
        frame.render_widget(Paragraph::new(detail_lines).wrap(Wrap { trim: true }), right_split[1]);
    } else {
        let details = Paragraph::new(detail_lines)
            .wrap(Wrap { trim: true })
            .block(details_block);
        frame.render_widget(details, body[1]);
    }

    // Prominent, always-visible Load Game panel (clickable!)
    app.menu_load_rect = chunks[2];
    let (load_border, load_lines) = if let Some(summary) = &app.save_summary {
        (
            Color::LightGreen,
            vec![Line::from(vec![
                Span::styled(
                    " [w / F9 / Klik] WCZYTAJ ZAPISANĄ GRĘ ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::LightGreen)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("   "),
                Span::styled(
                    summary.clone(),
                    Style::default()
                        .fg(Color::Rgb(255, 225, 110))
                        .add_modifier(Modifier::BOLD),
                ),
            ])],
        )
    } else {
        (
            Color::DarkGray,
            vec![Line::from(vec![
                Span::styled(
                    " [w / F9] Wczytaj zapisaną grę ",
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    "  —  Brak pliku zapisu (w trakcie gry lub w Sztabie użyj F5 lub Shift+S)",
                    Style::default().fg(Color::DarkGray),
                ),
            ])],
        )
    };
    let load_box = Paragraph::new(load_lines)
        .alignment(Alignment::Center)
        .block(rounded_block(" 💾 Odczyt stanu gry ", load_border));
    frame.render_widget(load_box, chunks[2]);

    let footer_line = if let Some(msg) = &app.status_message {
        Line::from(Span::styled(
            format!(" ! {} ", msg),
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ))
    } else {
        let footer_str = if app.dev_mode {
            " [DEV] [↑/↓] Kampania  [←/→ lub 1-9] Scenariusz  [Enter/Klik] Start  [w/F9] Wczytaj  [Ctrl+Q] Wyjście "
        } else {
            " [↑/↓] Kampania   [Enter / Klik] Nowa kampania   [w / F9] Wczytaj zapis   [Ctrl+Q] Wyjście "
        };
        Line::from(Span::styled(
            footer_str,
            Style::default().fg(Color::Black).bg(Color::Gray),
        ))
    };
    let footer = Paragraph::new(footer_line).alignment(Alignment::Center);
    frame.render_widget(footer, chunks[3]);
}

fn draw_campaign_hq(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let Some(prog) = &app.progress else { return };
    let Some(camp) = app.current_campaign() else { return };
    let next_sc = camp.scenarios.get(prog.scenario_idx);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(area);

    let next_name = next_sc
        .map(|s| format!("{}. {} ({})", prog.scenario_idx + 1, s.name, s.date))
        .unwrap_or_else(|| "Koniec kampanii".to_string());

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            format!(" 🏛  SZTAB KAMPANII — {} ", camp.meta.name.to_uppercase()),
            Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(255, 215, 85))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("   "),
        Span::styled(
            format!("💰 {} ", prog.prestige),
            Style::default()
                .fg(Color::Rgb(255, 220, 95))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" │ "),
        Span::styled(
            format!("👑 {}/{} ", prog.core_army.len(), MAX_CORE_UNITS),
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::raw(" │ Następna bitwa: "),
        Span::styled(
            next_name,
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        ),
    ]))
    .block(rounded_block("", Color::DarkGray));
    frame.render_widget(header, chunks[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(56), Constraint::Percentage(44)])
        .split(chunks[1]);

    let roster_items: Vec<ListItem> = prog
        .core_army
        .iter()
        .enumerate()
        .map(|(i, cu)| {
            let selected = i == app.hq_unit_idx;
            let (icon, ut_name) = camp
                .unit_types
                .get(&cu.type_id)
                .map(|u| (u.class.icon_for(camp.meta.theme), u.name.as_str()))
                .unwrap_or(('♟', cu.type_id.as_str()));
            let stars = (cu.experience / 100).clamp(0, 5);
            let prefix = if selected { "◆ " } else { "  " };
            let style = if selected {
                Style::default()
                    .fg(Color::Rgb(255, 220, 95))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(Line::from(Span::styled(
                format!(
                    "{}{} {:<22} [{:<18}] {:>2}/10  {}★",
                    prefix,
                    icon,
                    cu.name.chars().take(22).collect::<String>(),
                    ut_name.chars().take(18).collect::<String>(),
                    cu.strength,
                    stars
                ),
                style,
            )))
        })
        .collect();

    let roster_list = List::new(roster_items).block(rounded_block(
        " Twoja Armia Rdzeniowa (przechodzi do kolejnej bitwy) ",
        if app.hq_mode == HqMode::Roster {
            Color::Rgb(255, 215, 85)
        } else {
            Color::DarkGray
        },
    ));
    frame.render_widget(roster_list, body[0]);

    match app.hq_mode {
        HqMode::Roster => {
            let mut lines = Vec::new();
            if let Some(cu) = prog.core_army.get(app.hq_unit_idx) {
                if let Some(ut) = camp.unit_types.get(&cu.type_id) {
                    lines.push(Line::from(Span::styled(
                        format!("{} {} ({})", ut.class.icon_for(camp.meta.theme), cu.name, ut.name),
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    )));
                    lines.push(Line::from(format!(
                        "Klasa: {}  •  Siła: {}/10  •  Doświadczenie: {}",
                        ut.class.label_for(camp.meta.theme),
                        cu.strength,
                        cu.experience
                    )));
                    lines.push(Line::from(format!(
                        "Atak(M/T): {}/{}  Obr(O/B): {}/{}  Ruch: {}  Zas: {}",
                        ut.soft_attack,
                        ut.hard_attack,
                        ut.defense,
                        ut.close_defense,
                        ut.movement,
                        ut.range
                    )));
                    lines.push(Line::from(""));
                    lines.push(Line::from(Span::styled(
                        ut.description.clone(),
                        Style::default().fg(Color::Gray),
                    )));
                    lines.push(Line::from(""));

                    let missing = 10 - cu.strength;
                    if missing > 0 {
                        let base = ((ut.cost * missing) as f64 / 10.0).ceil() as i32;
                        let reg = base.max(10);
                        let elite = ((base * 3) / 2).max(10);
                        lines.push(Line::from(Span::styled(
                            format!(
                                "[r] Uzupełnienia regularne: {}P   [e] Elitarne: {}P",
                                reg, elite
                            ),
                            Style::default().fg(Color::Rgb(255, 220, 95)),
                        )));
                    } else {
                        let max_os = cu.max_overstrength();
                        if cu.strength < max_os {
                            let os_cost = overstrength_step_cost(ut);
                            lines.push(Line::from(Span::styled(
                                format!(
                                    "[o] Przepełnienie weterana (+1 siły, max {}): {}P",
                                    max_os, os_cost
                                ),
                                Style::default()
                                    .fg(Color::LightCyan)
                                    .add_modifier(Modifier::BOLD),
                            )));
                        } else if cu.strength > 10 {
                            lines.push(Line::from(Span::styled(
                                format!(
                                    "✓ Maksymalne przepełnienie weterana ({}/{})!",
                                    cu.strength, max_os
                                ),
                                Style::default().fg(Color::LightCyan),
                            )));
                        } else {
                            lines.push(Line::from(Span::styled(
                                "✓ Pełny stan (10/10). Zdobądź 1★, aby użyć [o] Przepełnienia.",
                                Style::default().fg(Color::LightGreen),
                            )));
                        }
                    }

                    let upgs = app.hq_current_upgrade_options();
                    if !upgs.is_empty() {
                        lines.push(Line::from(Span::styled(
                            format!("[u] Dostępne ulepszenia ({}):", upgs.len()),
                            Style::default()
                                .fg(Color::LightGreen)
                                .add_modifier(Modifier::BOLD),
                        )));
                        for (tid, uname, cost) in upgs {
                            let icon = camp
                                .unit_types
                                .get(&tid)
                                .map(|u| u.class.icon_for(camp.meta.theme))
                                .unwrap_or('▸');
                            lines.push(Line::from(format!("    ▸ {} {} ({}P)", icon, uname, cost)));
                        }
                    } else {
                        lines.push(Line::from(Span::styled(
                            "Najwyższy poziom wyposażenia w tej linii.",
                            Style::default().fg(Color::DarkGray),
                        )));
                    }
                    if let Some(tr_id) = cu.transport_id.as_deref() {
                        let tr_name = camp
                            .unit_types
                            .get(tr_id)
                            .map(|t| t.name.as_str())
                            .unwrap_or(tr_id);
                        lines.push(Line::from(Span::styled(
                            format!("▤ Transport organiczny: {}", tr_name),
                            Style::default().fg(Color::Rgb(255, 205, 85)),
                        )));
                    }
                    let tr_opts = app.hq_transport_options();
                    if !tr_opts.is_empty() {
                        lines.push(Line::from(Span::styled(
                            format!("[m] Transport organiczny ({} opcji)", tr_opts.len()),
                            Style::default()
                                .fg(Color::Rgb(255, 205, 85))
                                .add_modifier(Modifier::BOLD),
                        )));
                    }
                }
            }
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "[p] Kup nową jednostkę do armii",
                Style::default().fg(Color::Cyan),
            )));
            lines.push(Line::from(Span::styled(
                "[x] Rozwiąż wybraną jednostkę (+30% prestiżu)",
                Style::default().fg(Color::DarkGray),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                " [Enter] Przejdź do odprawy kolejnej bitwy ▸ ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightGreen)
                    .add_modifier(Modifier::BOLD),
            )));

            frame.render_widget(
                Paragraph::new(lines)
                    .wrap(Wrap { trim: true })
                    .block(rounded_block(" Akcje Sztabowe ", Color::Gray)),
                body[1],
            );
        }
        HqMode::Upgrade => {
            let opts = app.hq_current_upgrade_options();
            let items: Vec<ListItem> = opts
                .iter()
                .enumerate()
                .map(|(i, (tid, name, cost))| {
                    let sel = i == app.hq_sub_idx;
                    let afford = prog.prestige >= *cost;
                    let icon = camp
                        .unit_types
                        .get(tid)
                        .map(|u| u.class.icon_for(camp.meta.theme))
                        .unwrap_or('▸');
                    let style = if sel {
                        Style::default()
                            .fg(if afford { Color::Yellow } else { Color::LightRed })
                            .add_modifier(Modifier::BOLD)
                    } else if afford {
                        Style::default().fg(Color::White)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    };
                    ListItem::new(Line::from(Span::styled(
                        format!(
                            "{}{} {:<25} {:>4}P",
                            if sel { "◆ " } else { "  " },
                            icon,
                            name,
                            cost
                        ),
                        style,
                    )))
                })
                .collect();
            frame.render_widget(
                List::new(items).block(rounded_block(
                    " Wybierz ulepszenie (Enter: Zatwierdź, Esc: Anuluj) ",
                    Color::LightGreen,
                )),
                body[1],
            );
        }
        HqMode::Purchase => {
            let list = app.hq_purchasable_units();
            let items: Vec<ListItem> = list
                .iter()
                .enumerate()
                .map(|(i, (tid, name, cost))| {
                    let sel = i == app.hq_sub_idx;
                    let afford = prog.prestige >= *cost;
                    let icon = camp
                        .unit_types
                        .get(tid)
                        .map(|u| u.class.icon_for(camp.meta.theme))
                        .unwrap_or('♟');
                    let style = if sel {
                        Style::default()
                            .fg(if afford { Color::Yellow } else { Color::LightRed })
                            .add_modifier(Modifier::BOLD)
                    } else if afford {
                        Style::default().fg(Color::White)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    };
                    ListItem::new(Line::from(Span::styled(
                        format!(
                            "{}{} {:<26} {:>4}P",
                            if sel { "◆ " } else { "  " },
                            icon,
                            name,
                            cost
                        ),
                        style,
                    )))
                })
                .collect();
            frame.render_widget(
                List::new(items).block(rounded_block(
                    " Werbunek do Armii Rdzeniowej (Enter: Kup, Esc: Anuluj) ",
                    Color::Cyan,
                )),
                body[1],
            );
        }
        HqMode::Transport => {
            let opts = app.hq_transport_options();
            let items: Vec<ListItem> = opts
                .iter()
                .enumerate()
                .map(|(i, (tid, name, cost))| {
                    let sel = i == app.hq_sub_idx;
                    let afford = prog.prestige >= *cost;
                    let mov = camp.unit_types.get(tid).map(|t| t.movement).unwrap_or(5);
                    let style = if sel {
                        Style::default()
                            .fg(if afford { Color::Yellow } else { Color::LightRed })
                            .add_modifier(Modifier::BOLD)
                    } else if afford {
                        Style::default().fg(Color::White)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    };
                    ListItem::new(Line::from(Span::styled(
                        format!(
                            "{}▤ {:<22} 🥾 {}  {:>4}P",
                            if sel { "◆ " } else { "  " },
                            name,
                            mov,
                            cost
                        ),
                        style,
                    )))
                })
                .collect();
            frame.render_widget(
                List::new(items).block(rounded_block(
                    " Wybierz transport organiczny (Enter: Kup, Esc: Anuluj) ",
                    Color::Rgb(255, 205, 85),
                )),
                body[1],
            );
        }
    }

    let status_line = if let Some(msg) = &app.status_message {
        Line::from(Span::styled(
            format!(" {} ", msg),
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ))
    } else {
        Line::from(Span::styled(
            " [↑/↓] Oddział  [r/e] Uzupełnij  [o] Przepełn.  [u] Ulepsz  [p] Kup  [x] Rozwiąż  [F5/S] Zapisz  [Enter] Następna bitwa",
            Style::default().fg(Color::Gray),
        ))
    };
    frame.render_widget(Paragraph::new(status_line), chunks[2]);
}

fn draw_briefing(frame: &mut Frame, app: &App) {
    let area = centered_rect(76, 78, frame.area());
    let Some(camp) = app.current_campaign() else {
        return;
    };
    let sc_idx = app.current_scenario_idx();
    let Some(sc) = camp.scenarios.get(sc_idx) else {
        return;
    };
    let prestige = app
        .progress
        .as_ref()
        .map(|p| p.prestige)
        .unwrap_or(sc.player_prestige);

    let mut lines = vec![
        Line::from(Span::styled(
            format!(
                "📜 ODPRAWA SZTABOWA ({}/{}) — {}",
                sc_idx + 1,
                camp.scenarios.len(),
                sc.name.to_uppercase()
            ),
            Style::default()
                .fg(Color::Rgb(255, 220, 95))
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            format!("Data: {}  •  Miejsce: {}", sc.date, sc.location),
            Style::default().fg(Color::Cyan),
        )),
        Line::from(""),
        Line::from(sc.briefing.clone()),
        Line::from(""),
        Line::from(vec![
            Span::styled("Limit tur: ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!(
                    "{} (Wielkie Zwycięstwo do tury {})",
                    sc.max_turns, sc.major_victory_turns
                ),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("Dostępny prestiż: ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("{} (+{}/turę)", prestige, sc.prestige_per_turn),
                Style::default()
                    .fg(Color::Rgb(255, 220, 95))
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Cele strategiczne (★):",
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )),
    ];

    for obj in sc.objectives.iter().filter(|o| o.is_victory_hex) {
        lines.push(Line::from(format!(
            "  ★ {} ({},{}) — premia +{} prestiżu",
            obj.name, obj.col, obj.row, obj.prestige_bonus
        )));
    }

    if !sc.historical_note.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Tło historyczne:",
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            sc.historical_note.clone(),
            Style::default().fg(Color::Gray),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        " [Enter / Spacja / Klik] Rozpocznij bitwę     [Esc] Wróć ",
        Style::default()
            .fg(Color::Black)
            .bg(Color::Rgb(255, 220, 95))
            .add_modifier(Modifier::BOLD),
    )));

    let p = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(rounded_block(
            format!(" {} ", camp.meta.name),
            Color::Rgb(255, 215, 85),
        ));
    frame.render_widget(p, area);
}

fn draw_playing(frame: &mut Frame, app: &mut App, gfx: &mut GfxRenderer) {
    let area = frame.area();
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(area);

    if let Some(g) = &app.game {
        if let Some(banner) = &app.ai_banner {
            let hud = Line::from(vec![
                Span::styled(
                    " ⚔ TURA PRZECIWNIKA ",
                    Style::default()
                        .fg(Color::White)
                        .bg(Color::Rgb(190, 40, 45))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  "),
                Span::styled(
                    banner.clone(),
                    Style::default()
                        .fg(Color::Rgb(255, 195, 105))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "   [Spacja / Klik: Pomiń animację]",
                    Style::default().fg(Color::Gray),
                ),
            ]);
            frame.render_widget(Paragraph::new(hud), root[0]);
        } else if g.deployment_phase {
            let hud = Line::from(vec![
                Span::styled(
                    " 🎯 FAZA ROZSTAWIENIA ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Rgb(215, 145, 255))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  "),
                Span::styled(
                    "Kliknij jednostkę i przestaw/zamień na fioletowym polu rozstawienia",
                    Style::default().fg(Color::White),
                ),
                Span::raw("   "),
                Span::styled(
                    " [t] ROZPOCZNIJ BITWĘ ▸ ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::LightGreen)
                        .add_modifier(Modifier::BOLD),
                ),
            ]);
            frame.render_widget(Paragraph::new(hud), root[0]);
        } else {
            let (owned, total) = g.victory_hex_counts();
            let (ready_u, total_u) = g.player_action_counts();
            let core_u = g.player_core_count();
            let fow_tag = if g.fow_enabled { "🌫  ON" } else { "☀  OFF" };
            let ready_icon = if ready_u > 0 { "🟢 " } else { "⚫ " };
            let ready_color = if ready_u > 0 {
                Color::LightGreen
            } else {
                Color::DarkGray
            };
            let hud = Line::from(vec![
                Span::styled(
                    format!(
                        " 🚩 [{}/{}] {} ",
                        g.scenario_index + 1,
                        g.campaign.scenarios.len(),
                        g.scenario.name
                    ),
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Rgb(255, 215, 85))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!("  ⏳ {}/{} │ ", g.turn, g.max_turns)),
                Span::styled(
                    format!("⭐ {}/{} │ ", owned, total),
                    Style::default()
                        .fg(Color::LightGreen)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{}{}/{} │ ", ready_icon, ready_u, total_u),
                    Style::default()
                        .fg(ready_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("👑 {}/{} │ ", core_u, MAX_CORE_UNITS),
                    Style::default()
                        .fg(Color::Rgb(255, 220, 95))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("💰 {} (+{}/t) │ ", g.player_prestige, g.prestige_per_turn),
                    Style::default()
                        .fg(Color::Rgb(255, 220, 95))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    if g.next_weather != g.weather {
                        format!(
                            "{}{}→ {}│ ",
                            g.weather.icon_for(g.campaign.meta.theme),
                            g.weather.label_for(g.campaign.meta.theme),
                            g.next_weather.icon_for(g.campaign.meta.theme)
                        )
                    } else {
                        format!(
                            "{}{} │ ",
                            g.weather.icon_for(g.campaign.meta.theme),
                            g.weather.label_for(g.campaign.meta.theme)
                        )
                    },
                    Style::default().fg(Color::Rgb(170, 215, 255)),
                ),
                Span::styled(format!("[{}]", fow_tag), Style::default().fg(Color::Cyan)),
                if g.has_air_units() {
                    Span::styled(
                        if app.air_layer {
                            " │ [✈  POWIETRZE: a]"
                        } else {
                            " │ [🗺  ZIEMIA: a]"
                        },
                        Style::default()
                            .fg(if app.air_layer {
                                Color::Rgb(115, 245, 255)
                            } else {
                                Color::Gray
                            })
                            .add_modifier(Modifier::BOLD),
                    )
                } else {
                    Span::raw("")
                },
            ]);
            frame.render_widget(Paragraph::new(hud), root[0]);
        }
    }

    let main_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(37), Constraint::Min(44)])
        .split(root[1]);

    let mode_tag = if app.pixel_mode {
        format!(
            "GFX: {} {}% │ +/- zoom",
            app.gfx_protocol_label,
            (app.gfx_zoom() * 100.0).round() as i32
        )
    } else {
        "TEXT".to_string()
    };
    let map_block = rounded_block(
        format!(
            " ⬡ Mapa Operacyjna [{} │ g: tryb] (LPM: akcja │ PPM: odznacz) ",
            mode_tag
        ),
        Color::Rgb(110, 125, 140),
    );
    let map_inner = map_block.inner(main_cols[1]);
    app.map_rect = map_inner;
    frame.render_widget(map_block, main_cols[1]);

    let (vis_cols, vis_rows) = if app.pixel_mode {
        gfx.visible_hex_grid(map_inner, app.gfx_zoom())
    } else {
        (
            ((map_inner.width as i32).saturating_sub(2) / 8).max(1),
            ((map_inner.height as i32).saturating_sub(3) / 4).max(1),
        )
    };
    app.ensure_camera_visible(vis_cols, vis_rows);

    let mut new_minimap_rect = Rect::default();
    if let Some(g) = &app.game {
        new_minimap_rect = draw_inspector(frame, main_cols[0], app, g, vis_cols, vis_rows);
        if app.pixel_mode {
            gfx.ensure_frame(map_inner, app, g);
            if let Some(proto) = gfx.cached_protocol.as_mut() {
                frame.render_stateful_widget(StatefulImage::default(), map_inner, proto);
            }
        } else {
            render_hex_map(frame.buffer_mut(), map_inner, app, g);
        }
    }
    app.minimap_rect = new_minimap_rect;

    let status_line = if let Some(msg) = &app.status_message {
        Line::from(Span::styled(
            format!(" ✦ {} ", msg),
            Style::default()
                .fg(Color::Black)
                .bg(Color::Rgb(255, 200, 90))
                .add_modifier(Modifier::BOLD),
        ))
    } else if let Some((icon, full_name, type_name, side_col)) = app.game.as_ref().and_then(|g| {
        let h = app.cursor;
        let vis = g.is_visible_to_player(h);
        let u = g
            .unit_at_layer(h, app.air_layer)
            .filter(|u| u.side == Side::Player || vis)
            .or_else(|| app.selected_unit_id.and_then(|id| g.unit_by_id(id)))?;
        let ut = g.unit_type(&u.type_id);
        let col = if u.side == Side::Player {
            parse_color(&g.campaign.meta.player_faction.color)
        } else {
            parse_color(&g.campaign.meta.enemy_faction.color)
        };
        Some((ut.class.icon_for(g.campaign.meta.theme), u.name.clone(), ut.name.clone(), col))
    }) {
        Line::from(vec![
            Span::styled(
                format!(" {} {} ", icon, full_name),
                Style::default().fg(side_col).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("({})", type_name),
                Style::default().fg(Color::Rgb(175, 190, 205)),
            ),
            Span::styled("  │  ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                "[LPM/Enter] Akcja  [z] Cofnij  [n] Nast.  [r/e] Uzupeł.  [u] Ulepsz  [t] Tura  [?] Pomoc",
                Style::default().fg(Color::Gray),
            ),
        ])
    } else {
        Line::from(Span::styled(
            " [LPM/Enter] Akcja  [z] Cofnij ruch  [n] Nast.  [r/e] Uzupeł.  [u] Ulepsz  [s] Amun.  [p] Werbunek  [t] Koniec tury  [F5/S] Zapisz  [?] Pomoc",
            Style::default().fg(Color::Gray),
        ))
    };
    frame.render_widget(Paragraph::new(status_line).wrap(Wrap { trim: true }), root[2]);
}

/// Renders a seamless 10x5 odd-q hex map with subtle RGB terrain texture, auto-tiled rivers/roads,
/// full-color tabletop unit counters, and crisp highlight overlays.
fn render_hex_map(buf: &mut Buffer, area: Rect, app: &App, game: &GameState) {
    let player_color = parse_color(&game.campaign.meta.player_faction.color);
    let enemy_color = parse_color(&game.campaign.meta.enemy_faction.color);

    let max_vis_cols = ((area.width as i32) / 8 + 2).min(game.width as i32);
    let max_vis_rows = ((area.height as i32) / 4 + 2).min(game.height as i32);

    // Collect highlighted borders to draw in strict priority order on top of seamless landscape
    let mut border_overlays: Vec<(Hex, Color, bool)> = Vec::new();

    for r_off in 0..max_vis_rows {
        let row = app.camera_row + r_off;
        if row < 0 || row >= game.height as i32 {
            continue;
        }
        for c_off in 0..max_vis_cols {
            let col = app.camera_col + c_off;
            if col < 0 || col >= game.width as i32 {
                continue;
            }
            let hex = Hex::new(col, row);
            let x = area.x as i32 + c_off * 8;
            let y = area.y as i32 + r_off * 4 + (col & 1) * 2;

            let is_cursor = hex == app.cursor && !app.is_ai_animating();
            let is_ai_actor = app.ai_highlight_actor == Some(hex);
            let is_ai_target = app.ai_highlight_target == Some(hex);
            let is_selected = app
                .selected_unit_id
                .and_then(|id| game.unit_by_id(id))
                .map(|u| u.pos == hex)
                .unwrap_or(false);
            let is_attackable = app.attackable_hexes.contains(&hex);
            let is_reachable = app.reachable.contains_key(&hex);
            let is_deploy_zone = game.deployment_phase && game.deployment_hexes.contains(&hex);

            let visible = game.is_visible_to_player(hex);
            let explored = game.is_explored_by_player(hex);
            let terrain = game.terrain_at(hex);

            let mut bg_rgb = if !explored {
                (16, 18, 22)
            } else {
                let textured = hex_texture_rgb(terrain_bg_rgb(terrain, game.campaign.meta.theme), hex);
                if visible { textured } else { dim_rgb(textured) }
            };

            let is_transport_reachable = app.transport_reachable.contains_key(&hex);
            if is_deploy_zone {
                bg_rgb = blend_rgb(bg_rgb, (150, 75, 195), 0.34);
            }
            if is_transport_reachable {
                bg_rgb = blend_rgb(bg_rgb, (185, 138, 38), 0.36);
            }
            if is_reachable {
                bg_rgb = blend_rgb(bg_rgb, (28, 130, 168), 0.36);
            }
            if is_attackable {
                bg_rgb = blend_rgb(bg_rgb, (190, 34, 42), 0.48);
            }
            if is_selected {
                bg_rgb = blend_rgb(bg_rgb, (30, 150, 80), 0.42);
            }
            if is_ai_target {
                if app.ai_highlight_is_attack {
                    bg_rgb = blend_rgb(bg_rgb, (220, 45, 45), 0.58);
                } else {
                    bg_rgb = blend_rgb(bg_rgb, (170, 110, 35), 0.32);
                }
            }
            if is_ai_actor {
                if app.ai_highlight_is_attack {
                    bg_rgb = blend_rgb(bg_rgb, (225, 95, 30), 0.52);
                } else {
                    bg_rgb = blend_rgb(bg_rgb, (210, 125, 35), 0.45);
                }
            }
            if is_cursor {
                bg_rgb = brighten_rgb(bg_rgb, 32);
            }

            let bg_color = Color::Rgb(bg_rgb.0, bg_rgb.1, bg_rgb.2);

            draw_single_hex(
                buf,
                area,
                x,
                y,
                hex,
                game,
                app.air_layer,
                bg_rgb,
                bg_color,
                player_color,
                enemy_color,
            );

            if is_deploy_zone {
                border_overlays.push((hex, Color::Rgb(205, 125, 245), false));
            }
            if is_transport_reachable {
                border_overlays.push((hex, Color::Rgb(250, 195, 75), false));
            }
            if is_reachable {
                border_overlays.push((hex, Color::Rgb(75, 215, 240), false));
            }
            if is_attackable {
                border_overlays.push((hex, Color::Rgb(255, 85, 85), true));
            }
            if is_selected {
                border_overlays.push((hex, Color::Rgb(95, 245, 135), true));
            }
            if is_ai_target {
                let col = if app.ai_highlight_is_attack {
                    Color::Rgb(255, 75, 75)
                } else {
                    Color::Rgb(200, 145, 65)
                };
                border_overlays.push((hex, col, app.ai_highlight_is_attack));
            }
            if is_ai_actor {
                let col = if app.ai_highlight_is_attack {
                    Color::Rgb(255, 130, 50)
                } else {
                    Color::Rgb(255, 175, 65)
                };
                border_overlays.push((hex, col, true));
            }
            if is_cursor {
                border_overlays.push((hex, Color::Rgb(255, 232, 105), true));
            }
        }
    }

    for (hex, border_color, thick) in border_overlays {
        let c_off = hex.col - app.camera_col;
        let r_off = hex.row - app.camera_row;
        let x = area.x as i32 + c_off * 8;
        let y = area.y as i32 + r_off * 4 + (hex.col & 1) * 2;
        draw_hex_border_overlay(buf, area, x, y, border_color, thick);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_single_hex(
    buf: &mut Buffer,
    area: Rect,
    x: i32,
    y: i32,
    hex: Hex,
    game: &GameState,
    air_layer: bool,
    bg_rgb: (u8, u8, u8),
    bg: Color,
    player_color: Color,
    enemy_color: Color,
) {
    // Seamless terrain-tinted subtle border (no black wire gaps!)
    let grid_rgb = darken_rgb(bg_rgb, 13);
    draw_hex_border_seamless(
        buf,
        area,
        x,
        y,
        Color::Rgb(grid_rgb.0, grid_rgb.1, grid_rgb.2),
        bg,
    );

    let visible = game.is_visible_to_player(hex);
    let explored = game.is_explored_by_player(hex);

    if !explored {
        let fog = Style::default().fg(Color::Rgb(36, 40, 50)).bg(bg);
        put_str(buf, area, x + 2, y + 1, "░░░░░░", fog);
        put_str(buf, area, x + 1, y + 2, "░░░░░░░░", fog);
        put_str(buf, area, x + 1, y + 3, "░░░░░░░░", fog);
        return;
    }

    let terrain = game.terrain_at(hex);
    let dim_mod = if visible { Modifier::empty() } else { Modifier::DIM };

    // Auto-tile continuous rivers and roads along shared hex edges!
    draw_terrain_connections(buf, area, x, y, hex, game, terrain, visible);

    // Line 1 (6 chars, x+2..x+8): objective flag or terrain glyph
    if let Some(obj) = game.objectives.get(&hex) {
        let owner_color = match obj.owner {
            Some(Side::Player) => player_color,
            Some(Side::Enemy) => enemy_color,
            None => Color::White,
        };
        let badge = match (obj.is_victory_hex, obj.is_deploy_hex) {
            (true, true) => " ★ ✚  ",
            (true, false) => "  ★   ",
            (false, true) => "  ✚   ",
            (false, false) => "  ⚑   ",
        };
        put_str(
            buf,
            area,
            x + 2,
            y + 1,
            badge,
            Style::default()
                .fg(owner_color)
                .bg(bg)
                .add_modifier(Modifier::BOLD | dim_mod),
        );
    } else {
        let top_glyph = match terrain {
            TerrainType::Clear => " ·  · ",
            TerrainType::Forest => " ♣♠♣  ",
            TerrainType::Hill => " ▲△▲  ",
            TerrainType::Mountain => " ▲█▲  ",
            TerrainType::Town => " ⌂▪⌂  ",
            TerrainType::City => " ▓⌂▓  ",
            TerrainType::Fort => " ╬█╬  ",
            TerrainType::River => " ≈≈≈≈ ",
            TerrainType::Bridge => " ╞══╡ ",
            TerrainType::Swamp => " ░≈░  ",
            TerrainType::Road => " ─══─ ",
            TerrainType::Water => " ~~~~ ",
            TerrainType::Airfield => "═✈ ══ ",
        };
        put_str(
            buf,
            area,
            x + 2,
            y + 1,
            top_glyph,
            Style::default()
                .fg(terrain_fg(terrain))
                .bg(bg)
                .add_modifier(dim_mod),
        );
    }

    let shown_unit = game
        .unit_at_layer(hex, air_layer)
        .filter(|u| u.side == Side::Player || visible);
    let other_layer_occupied = game
        .unit_at_exact_layer(hex, !air_layer)
        .filter(|u| u.side == Side::Player || visible)
        .is_some();

    if let Some(unit) = shown_unit {
        let ut = game.unit_type(&unit.type_id);
        let can_act = unit.side == Side::Player && game.unit_can_act(unit);
        let faction_color_name = if unit.side == Side::Player {
            &game.campaign.meta.player_faction.color
        } else {
            &game.campaign.meta.enemy_faction.color
        };
        let (top_rgb, bot_rgb) = faction_counter_bg(
            faction_color_name,
            unit.is_core,
            can_act,
            unit.side == Side::Player,
        );
        let counter_top_bg = Color::Rgb(top_rgb.0, top_rgb.1, top_rgb.2);
        let counter_bot_bg = Color::Rgb(bot_rgb.0, bot_rgb.1, bot_rgb.2);

        // Full-color tabletop unit counter! (centered 6 cols inside 8-col hex interior)
        put_str(buf, area, x + 1, y + 2, " ", Style::default().bg(bg));
        put_str(buf, area, x + 8, y + 2, " ", Style::default().bg(bg));
        put_str(buf, area, x + 1, y + 3, " ", Style::default().bg(bg));
        put_str(buf, area, x + 8, y + 3, " ", Style::default().bg(bg));

        let eff_ut = game.unit_effective_type(unit);
        let icon = eff_ut.class.icon_for(game.campaign.meta.theme);
        let short3: String = eff_ut.short.chars().take(3).collect();
        let line2 = format!("{} {:<3} ", icon, short3);
        let text_fg = if unit.side == Side::Player && !can_act {
            Color::Rgb(195, 205, 220)
        } else {
            Color::White
        };
        let bold = if can_act || unit.side == Side::Enemy {
            Modifier::BOLD
        } else {
            Modifier::empty()
        };
        put_str(
            buf,
            area,
            x + 2,
            y + 2,
            &line2,
            Style::default()
                .fg(text_fg)
                .bg(counter_top_bg)
                .add_modifier(bold),
        );
        if other_layer_occupied {
            put_str(
                buf,
                area,
                x + 8,
                y + 2,
                if air_layer { "▾" } else { "▴" },
                Style::default()
                    .fg(Color::Rgb(255, 220, 95))
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            );
        }
        if ut.aura_bonus > 0 {
            put_str(
                buf,
                area,
                x + 1,
                y + 2,
                "✦",
                Style::default()
                    .fg(Color::Rgb(115, 245, 255))
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            );
        } else if game.aura_bonus_for(unit.id) > 0 {
            put_str(
                buf,
                area,
                x + 1,
                y + 2,
                "+",
                Style::default()
                    .fg(Color::Rgb(85, 215, 240))
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            );
        }

        // Counter bottom strip: Strength (Gold=Core, Silver=Aux) + Action dot + Veteran Star
        let str_color = if unit.strength <= 3 {
            Color::Rgb(255, 110, 110)
        } else if unit.side == Side::Player && unit.is_core {
            Color::Rgb(255, 222, 95)
        } else if unit.side == Side::Player {
            Color::Rgb(205, 215, 225)
        } else {
            Color::White
        };
        put_str(
            buf,
            area,
            x + 2,
            y + 3,
            &format!("{:>2} ", unit.strength),
            Style::default()
                .fg(str_color)
                .bg(counter_bot_bg)
                .add_modifier(Modifier::BOLD),
        );

        if unit.side == Side::Player {
            let dot_color = if !unit.has_moved {
                if ut.has_recon_move() {
                    Some(Color::Rgb(245, 95, 255))
                } else {
                    Some(Color::LightGreen)
                }
            } else if !unit.has_attacked && !game.attackable_targets(unit.id).is_empty() {
                Some(Color::LightRed)
            } else {
                None
            };
            if let Some(col) = dot_color {
                put_str(
                    buf,
                    area,
                    x + 5,
                    y + 3,
                    "●",
                    Style::default()
                        .fg(col)
                        .bg(counter_bot_bg)
                        .add_modifier(Modifier::BOLD),
                );
            } else {
                put_str(buf, area, x + 5, y + 3, " ", Style::default().bg(counter_bot_bg));
            }
        } else {
            put_str(buf, area, x + 5, y + 3, " ", Style::default().bg(counter_bot_bg));
        }

        let stars = unit.stars();
        let (star_mark, star_color) = if stars > 0 {
            ("★ ", star_tier_color(stars))
        } else {
            ("  ", Color::Reset)
        };
        put_str(
            buf,
            area,
            x + 6,
            y + 3,
            star_mark,
            Style::default()
                .fg(star_color)
                .bg(counter_bot_bg)
                .add_modifier(Modifier::BOLD),
        );
    } else {
        // Rich terrain interior for empty hexes (8 cols wide)
        let theme = game.campaign.meta.theme;
        let (mid_pat, bot_pat) = if !visible {
            ("   ··   ", "        ")
        } else if theme == CampaignTheme::Space {
            match terrain {
                TerrainType::Clear => ("  ·   ✦ ", "    ·   "),
                TerrainType::Forest => (" ○ ● ○  ", "  ● ○ ● "),
                TerrainType::Hill => ("  ░▒▓▒  ", " ░▒░░▒  "),
                TerrainType::Mountain => (" ╭▓▓▓▓╮ ", " ╰▓▓▓▓╯ "),
                TerrainType::Town => (" ─┤◈├─  ", "  ─┴─   "),
                TerrainType::City => (" ═┤◉├─═ ", "  ═╬═   "),
                TerrainType::Fort => (" ╬═◈═╬  ", "  ╬══╬  "),
                TerrainType::River => (" ※ · ※  ", "  · ※ · "),
                TerrainType::Bridge => (" ╞═◈═╡  ", "  · ·   "),
                TerrainType::Swamp => (" ◌░◌░◌  ", "  ░◌░◌  "),
                TerrainType::Road => (" ──··── ", "        "),
                TerrainType::Water => (" ·    · ", "   ·    "),
                TerrainType::Airfield => (" ═✈ ═══ ", "  ─ ─ ─ "),
            }
        } else {
            match terrain {
                TerrainType::Clear => ("  ·   · ", "    ·   "),
                TerrainType::Forest => (" ♠ ♣ ♠  ", "  ♣ ♠ ♣ "),
                TerrainType::Hill => ("  ╱▲╲   ", " ╱   ╲  "),
                TerrainType::Mountain => (" ╱█╲╱▲╲ ", " ▓▓▓▓▓▓ "),
                TerrainType::Town => ("  ⌂▪▪⌂  ", "  ▪⌂⌂▪  "),
                TerrainType::City => (" ▓⌂██⌂▓ ", "  ▓⌂⌂▓  "),
                TerrainType::Fort => (" ╬▓▓▓▓╬ ", "  ╬══╬  "),
                TerrainType::River => (" ≈≈≈≈≈≈ ", "  ≈≈≈≈  "),
                TerrainType::Bridge => (" ≈╞══╡≈ ", "  ≈≈≈≈  "),
                TerrainType::Swamp => (" ░≈░≈░  ", "  ≈░≈░  "),
                TerrainType::Road => (" ──══── ", "        "),
                TerrainType::Water => (" ~~~~~~ ", "  ~~~~  "),
                TerrainType::Airfield => (" ═✈ ═══ ", "  ─ ─ ─ "),
            }
        };
        let fg_col = if theme == CampaignTheme::Space {
            match terrain {
                TerrainType::Clear | TerrainType::Water => Color::Rgb(140, 170, 220),
                TerrainType::Forest => Color::Rgb(165, 158, 150),
                TerrainType::Hill => Color::Rgb(175, 120, 235),
                TerrainType::Mountain => Color::Rgb(150, 148, 158),
                TerrainType::Town | TerrainType::City => Color::Rgb(120, 220, 255),
                TerrainType::Fort => Color::Rgb(245, 145, 225),
                TerrainType::River => Color::Rgb(245, 95, 105),
                TerrainType::Bridge | TerrainType::Road => Color::Rgb(95, 225, 250),
                TerrainType::Swamp => Color::Rgb(95, 215, 220),
                TerrainType::Airfield => Color::Rgb(200, 235, 255),
            }
        } else {
            terrain_fg(terrain)
        };
        put_str(
            buf,
            area,
            x + 1,
            y + 2,
            mid_pat,
            Style::default()
                .fg(fg_col)
                .bg(bg)
                .add_modifier(dim_mod),
        );
        put_str(
            buf,
            area,
            x + 1,
            y + 3,
            bot_pat,
            Style::default()
                .fg(fg_col)
                .bg(bg)
                .add_modifier(Modifier::DIM),
        );
    }
}

/// Auto-tiles rivers and roads across shared hex edges so they flow continuously!
#[allow(clippy::too_many_arguments)]
fn draw_terrain_connections(
    buf: &mut Buffer,
    area: Rect,
    x: i32,
    y: i32,
    hex: Hex,
    game: &GameState,
    terrain: TerrainType,
    visible: bool,
) {
    let neighbors = hex.neighbors();
    // Neighbor indices in hex.rs: 0=NE, 1=SE, 2=S, 3=SW, 4=NW, 5=N
    let water_here = is_water_connect(terrain);
    let road_here = is_road_connect(terrain);
    if !water_here && !road_here {
        return;
    }

    let river_bg = if visible {
        Color::Rgb(16, 52, 96)
    } else {
        Color::Rgb(8, 26, 48)
    };
    let river_fg = Color::Rgb(105, 195, 255);
    let road_bg = if visible {
        Color::Rgb(62, 52, 36)
    } else {
        Color::Rgb(31, 26, 18)
    };
    let road_fg = Color::Rgb(210, 185, 135);

    for (dir, &nb) in neighbors.iter().enumerate() {
        if !game.in_bounds(nb) || !game.is_explored_by_player(nb) {
            continue;
        }
        let nt = game.terrain_at(nb);
        let connect_water = water_here && is_water_connect(nt);
        let connect_road = road_here && is_road_connect(nt) && !connect_water;
        if !connect_water && !connect_road {
            continue;
        }
        let st = if connect_water {
            Style::default().fg(river_fg).bg(river_bg)
        } else {
            Style::default().fg(road_fg).bg(road_bg)
        };
        let glyph = if connect_water { "≈" } else { "═" };
        match dir {
            5 => put_str(buf, area, x + 4, y, if connect_water { "≈≈" } else { "║║" }, st), // N
            2 => put_str(buf, area, x + 4, y + 4, if connect_water { "≈≈" } else { "║║" }, st), // S
            0 => put_str(buf, area, x + 8, y + 1, glyph, st), // NE
            1 => put_str(buf, area, x + 9, y + 3, glyph, st), // SE
            3 => put_str(buf, area, x, y + 3, glyph, st),     // SW
            4 => put_str(buf, area, x + 1, y + 1, glyph, st), // NW
            _ => {}
        }
    }
}

/// Draws seamless 10x5 hex border WITH terrain background so there are no black gaps.
fn draw_hex_border_seamless(
    buf: &mut Buffer,
    area: Rect,
    x: i32,
    y: i32,
    fg: Color,
    bg: Color,
) {
    let st = Style::default().fg(fg).bg(bg);
    put_str(buf, area, x + 2, y, "──────", st);
    put_str(buf, area, x + 1, y + 1, "╱", st);
    put_str(buf, area, x + 8, y + 1, "╲", st);
    put_str(buf, area, x, y + 2, "╱", st);
    put_str(buf, area, x + 9, y + 2, "╲", st);
    put_str(buf, area, x, y + 3, "╲", st);
    put_str(buf, area, x + 9, y + 3, "╱", st);
    put_str(buf, area, x + 1, y + 4, "╲──────╱", st);
}

/// Draws highlighted 10x5 hex borders on top, preserving underlying terrain background.
fn draw_hex_border_overlay(buf: &mut Buffer, area: Rect, x: i32, y: i32, color: Color, thick: bool) {
    let mut st = Style::default().fg(color);
    if thick {
        st = st.add_modifier(Modifier::BOLD);
    }
    let horiz = if thick { "━━━━━━" } else { "──────" };
    put_border_str(buf, area, x + 2, y, horiz, st);
    put_border_str(buf, area, x + 1, y + 1, "╱", st);
    put_border_str(buf, area, x + 8, y + 1, "╲", st);
    put_border_str(buf, area, x, y + 2, "╱", st);
    put_border_str(buf, area, x + 9, y + 2, "╲", st);
    put_border_str(buf, area, x, y + 3, "╲", st);
    put_border_str(buf, area, x + 9, y + 3, "╱", st);
    put_border_str(buf, area, x + 1, y + 4, "╲", st);
    put_border_str(buf, area, x + 2, y + 4, horiz, st);
    put_border_str(buf, area, x + 8, y + 4, "╱", st);
}

fn put_border_str(buf: &mut Buffer, area: Rect, x: i32, y: i32, s: &str, style: Style) {
    if y < area.y as i32 || y >= (area.y + area.height) as i32 {
        return;
    }
    for (i, ch) in s.chars().enumerate() {
        let cx = x + i as i32;
        if cx >= area.x as i32 && cx < (area.x + area.width) as i32 {
            let cell = &mut buf[(cx as u16, y as u16)];
            cell.set_char(ch);
            cell.set_fg(style.fg.unwrap_or(Color::Reset));
            cell.modifier = style.add_modifier;
        }
    }
}

fn put_str(buf: &mut Buffer, area: Rect, x: i32, y: i32, s: &str, style: Style) {
    if y < area.y as i32 || y >= (area.y + area.height) as i32 {
        return;
    }
    for (i, ch) in s.chars().enumerate() {
        let cx = x + i as i32;
        if cx >= area.x as i32 && cx < (area.x + area.width) as i32 {
            let cell = &mut buf[(cx as u16, y as u16)];
            cell.set_char(ch);
            cell.set_style(style);
        }
    }
}

fn star_tier_color(tier: i32) -> Color {
    match tier {
        1 => Color::Rgb(205, 135, 75),  // Miedziana / brązowa (1★)
        2 => Color::Rgb(215, 225, 235), // Srebrna (2★)
        3 => Color::Rgb(255, 215, 65),  // Złota (3★)
        4 => Color::Rgb(85, 235, 245),  // Cyjanowa / platynowa (4★)
        5 => Color::Rgb(235, 115, 255), // Purpurowa elita (5★)
        _ => Color::Reset,
    }
}

fn make_bar(cur: i32, max: i32, filled: char, empty: char) -> String {
    let m = max.max(1) as usize;
    let c = cur.clamp(0, max) as usize;
    let mut s = String::with_capacity(m * 3);
    for _ in 0..c {
        s.push(filled);
    }
    for _ in c..m {
        s.push(empty);
    }
    s
}

fn wrap_unit_name_two_lines(name: &str, max_first: usize, max_second: usize) -> (String, Option<String>) {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max_first {
        return (name.to_string(), None);
    }

    let ellipsize = |s: &str, limit: usize| -> String {
        let trimmed = s.trim();
        let count = trimmed.chars().count();
        if count <= limit {
            trimmed.to_string()
        } else {
            let mut out: String = trimmed.chars().take(limit.saturating_sub(1)).collect();
            out.push('…');
            out
        }
    };

    // Prefer splitting cleanly before a parenthetical suffix like " (Kleszcze Płn.)"
    if let Some(paren_byte) = name.find(" (") {
        let head = name[..paren_byte].trim();
        let tail = name[paren_byte + 1..].trim();
        if !head.is_empty() && head.chars().count() <= max_first {
            return (head.to_string(), Some(ellipsize(tail, max_second)));
        }
    }

    // Otherwise split on the last space within max_first
    let split_idx = chars[..max_first]
        .iter()
        .rposition(|&c| c == ' ')
        .filter(|&idx| idx >= max_first / 3)
        .unwrap_or(max_first);
    let first: String = chars[..split_idx].iter().collect();
    let rest: String = chars[split_idx..].iter().collect();
    (first.trim_end().to_string(), Some(ellipsize(&rest, max_second)))
}

fn draw_inspector(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    game: &GameState,
    vis_cols: i32,
    vis_rows: i32,
) -> Rect {
    let minimap_rows = ((game.height.div_ceil(2) as u16) + 2).clamp(6, 11);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(minimap_rows),
            Constraint::Length(8),
            Constraint::Length(12),
            Constraint::Length(6),
            Constraint::Min(4),
        ])
        .split(area);

    // 0. Interactive Half-Block UTF-8 Minimap (click/drag to jump camera!)
    let mm_block = rounded_block(" 🧭 Minimapa (LPM: skocz) ", Color::Rgb(110, 125, 140));
    let mm_inner = mm_block.inner(chunks[0]);
    frame.render_widget(mm_block, chunks[0]);
    render_minimap(frame.buffer_mut(), mm_inner, app, game, vis_cols, vis_rows);

    let h = app.cursor;
    let visible = game.is_visible_to_player(h);
    let explored = game.is_explored_by_player(h);
    let mut hex_lines = vec![Line::from(Span::styled(
        format!("⬡ Heks ({}, {})", h.col, h.row),
        Style::default()
            .fg(Color::Rgb(255, 220, 95))
            .add_modifier(Modifier::BOLD),
    ))];
    if !explored {
        hex_lines.push(Line::from(Span::styled(
            "Teren niezbadany (Mgła wojny)",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        let t = game.terrain_at(h);
        let theme = game.campaign.meta.theme;
        hex_lines.push(Line::from(vec![
            Span::raw(t.inspector_icon_for(theme)),
            Span::styled(
                t.name_for(theme),
                Style::default()
                    .fg(terrain_fg(t))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("  (🛡  {:+})", t.defense_bonus())),
        ]));
        let fmt_cost = |c: UnitClass| -> String {
            match t.move_cost(c) {
                Some(v) => v.to_string(),
                None => "×".to_string(),
            }
        };
        let stop_note = if t == TerrainType::River { " STOP" } else { "" };
        hex_lines.push(Line::from(vec![
            Span::styled("Ruch: ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!(
                    "{} {}  {} {}  {} {}  {} {}{}",
                    UnitClass::Infantry.icon_for(theme),
                    fmt_cost(UnitClass::Infantry),
                    UnitClass::Skirmisher.icon_for(theme),
                    fmt_cost(UnitClass::Skirmisher),
                    UnitClass::Cavalry.icon_for(theme),
                    fmt_cost(UnitClass::Cavalry),
                    UnitClass::Artillery.icon_for(theme),
                    fmt_cost(UnitClass::Artillery),
                    stop_note
                ),
                Style::default().fg(Color::Cyan),
            ),
        ]));
        let path_note = app
            .reachable
            .get(&h)
            .map(|c| format!(" │ Koszt tu: {}", c))
            .unwrap_or_default();
        hex_lines.push(Line::from(format!(
            "Okop. maks: {}{}{}",
            t.max_entrenchment(),
            path_note,
            if visible { "" } else { " [FoW]" }
        )));
        if let Some(obj) = game.objectives.get(&h) {
            let owner_txt = match obj.owner {
                Some(Side::Player) => game.campaign.meta.player_faction.short.as_str(),
                Some(Side::Enemy) => game.campaign.meta.enemy_faction.short.as_str(),
                None => "Neutralny",
            };
            let tags = format!(
                "{}{}",
                if obj.is_victory_hex { "⭐ Cel  " } else { "" },
                if obj.is_deploy_hex { "⛺ Mobiliz." } else { "" }
            );
            hex_lines.push(Line::from(Span::styled(
                format!("{} [{}] {}", obj.name, owner_txt, tags),
                Style::default().fg(Color::Cyan),
            )));
        }
    }
    frame.render_widget(
        Paragraph::new(hex_lines)
            .wrap(Wrap { trim: true })
            .block(rounded_block(" 🗺  Teren ", Color::Rgb(110, 125, 140))),
        chunks[1],
    );

    let inspected = game
        .unit_at_layer(h, app.air_layer)
        .filter(|u| u.side == Side::Player || visible)
        .or_else(|| app.selected_unit_id.and_then(|id| game.unit_by_id(id)));

    let mut unit_lines = Vec::new();
    if let Some(u) = inspected {
        let ut = game.unit_type(&u.type_id);
        let side_color = if u.side == Side::Player {
            parse_color(&game.campaign.meta.player_faction.color)
        } else {
            parse_color(&game.campaign.meta.enemy_faction.color)
        };
        let str_color = if u.strength >= 7 {
            Color::LightGreen
        } else if u.strength >= 4 {
            Color::Rgb(255, 220, 95)
        } else {
            Color::LightRed
        };

        // Line 1 (and optional Line 1b): Icon + unit name, cleanly wrapped to up to 2 lines
        let inner_w = chunks[2].width.saturating_sub(2) as usize;
        let max_first = inner_w.saturating_sub(3).max(12);
        let max_second = inner_w.saturating_sub(2).max(12);
        let (name_line1, name_line2) = wrap_unit_name_two_lines(&u.name, max_first, max_second);
        let theme = game.campaign.meta.theme;
        unit_lines.push(Line::from(Span::styled(
            format!("{} {}", ut.class.icon_for(theme), name_line1),
            Style::default().fg(side_color).add_modifier(Modifier::BOLD),
        )));
        if let Some(sub) = name_line2 {
            unit_lines.push(Line::from(Span::styled(
                format!("  {}", sub),
                Style::default().fg(side_color),
            )));
        }

        // Line 2: Class · Heavy/Light │ Core/Aux
        let mut meta_spans = vec![
            Span::styled(ut.class.label_for(theme), Style::default().fg(Color::White)),
            Span::styled(" · ", Style::default().fg(Color::DarkGray)),
            if ut.is_hard_target {
                Span::styled(
                    "CIĘŻKA",
                    Style::default()
                        .fg(Color::Rgb(245, 165, 85))
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::styled("LEKKA", Style::default().fg(Color::Gray))
            },
        ];
        if ut.has_recon_move() {
            meta_spans.push(Span::styled(
                " [ZWIAD]",
                Style::default()
                    .fg(Color::Rgb(245, 95, 255))
                    .add_modifier(Modifier::BOLD),
            ));
        }
        if let Some(tr) = game.unit_transport_type(u) {
            if u.embarked {
                meta_spans.push(Span::styled(
                    format!(" [▤ W TRANSP.: {}]", tr.short),
                    Style::default()
                        .fg(Color::Rgb(255, 195, 75))
                        .add_modifier(Modifier::BOLD),
                ));
            } else {
                meta_spans.push(Span::styled(
                    format!(" [▤ {}]", tr.short),
                    Style::default().fg(Color::Rgb(220, 185, 95)),
                ));
            }
        }
        if ut.is_carrier {
            meta_spans.push(Span::styled(
                " [LOTNISK.]",
                Style::default()
                    .fg(Color::Rgb(120, 225, 255))
                    .add_modifier(Modifier::BOLD),
            ));
        } else if ut.carrier_capable {
            meta_spans.push(Span::styled(
                " [POKŁAD.]",
                Style::default().fg(Color::Rgb(120, 225, 255)),
            ));
        }
        if ut.aura_bonus > 0 {
            meta_spans.push(Span::styled(
                format!(" ✦ AURA +{}", ut.aura_bonus),
                Style::default()
                    .fg(Color::Rgb(115, 245, 255))
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            let received_aura = game.aura_bonus_for(u.id);
            if received_aura > 0 {
                meta_spans.push(Span::styled(
                    format!(" ✦ +{} (aura)", received_aura),
                    Style::default().fg(Color::Rgb(95, 220, 245)),
                ));
            }
        }
        if u.side == Side::Player {
            meta_spans.push(Span::styled(" │ ", Style::default().fg(Color::DarkGray)));
            if u.is_core {
                meta_spans.push(Span::styled(
                    "👑 RDZEŃ",
                    Style::default()
                        .fg(Color::Rgb(255, 215, 85))
                        .add_modifier(Modifier::BOLD),
                ));
            } else {
                meta_spans.push(Span::styled(
                    "🛡  POMOCN.",
                    Style::default().fg(Color::Rgb(175, 190, 205)),
                ));
            }
        }
        unit_lines.push(Line::from(meta_spans));

        // Line 3: Strength bar + per-tier color-coded Experience stars (filled & empty)
        let bar_max = u.strength.max(10);
        let eff_str_color = if u.strength > 10 {
            Color::LightCyan
        } else {
            str_color
        };
        let mut str_spans = vec![
            Span::styled("Siła ", Style::default().fg(Color::Gray)),
            Span::styled(
                make_bar(u.strength.min(10), 10, '█', '░'),
                Style::default().fg(eff_str_color),
            ),
            Span::styled(
                format!(" {:>2}/{} ", u.strength, bar_max),
                Style::default().fg(if u.strength > 10 { Color::LightCyan } else { Color::White }),
            ),
        ];
        let u_stars = u.stars();
        for tier in 1..=5 {
            let color = star_tier_color(tier);
            if tier <= u_stars {
                str_spans.push(Span::styled(
                    "★",
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ));
            } else {
                str_spans.push(Span::styled(
                    "☆",
                    Style::default().fg(color).add_modifier(Modifier::DIM),
                ));
            }
        }
        unit_lines.push(Line::from(str_spans));

        // Line 4: Ammo bar + Supply status
        let supply = game.supply_level(u.id);
        let mut ammo_spans = vec![
            Span::styled("Amun ", Style::default().fg(Color::Gray)),
            Span::styled(
                make_bar(u.ammo, ut.ammo, '●', '○'),
                Style::default().fg(Color::Cyan),
            ),
            Span::raw(format!(" {}/{}", u.ammo, ut.ammo)),
        ];
        let max_fuel = game.unit_max_fuel(u);
        if max_fuel > 0 {
            let low_thresh = if ut.is_air() { ut.movement + 2 } else { 3 };
            let f_col = if u.fuel <= low_thresh {
                Color::LightRed
            } else {
                Color::Rgb(255, 215, 95)
            };
            ammo_spans.push(Span::styled(
                format!("  ⛽ {}/{}", u.fuel, max_fuel),
                Style::default().fg(f_col).add_modifier(Modifier::BOLD),
            ));
        } else if supply < 100 {
            let (s_txt, s_col) = if supply == 0 {
                ("  📦 0%!", Color::LightRed)
            } else {
                ("  📦 50%", Color::Rgb(255, 190, 75))
            };
            ammo_spans.push(Span::styled(
                s_txt,
                Style::default().fg(s_col).add_modifier(Modifier::BOLD),
            ));
        }
        unit_lines.push(Line::from(ammo_spans));
        // Line 5: Subtle separator
        unit_lines.push(Line::from(Span::styled(
            "─────────────────────────────────",
            Style::default().fg(Color::DarkGray),
        )));

        // Line 6: Combat stats (Attack M/T/L, Defense O/B/L, Initiative)
        let atk_str = if ut.air_attack > 0 {
            format!("{}/{}/{}", ut.soft_attack, ut.hard_attack, ut.air_attack)
        } else {
            format!("{}/{}", ut.soft_attack, ut.hard_attack)
        };
        let def_str = if ut.air_defense.is_some() || ut.is_air() || ut.air_attack > 0 {
            format!(
                "{}/{}/{}",
                ut.defense,
                ut.close_defense,
                ut.effective_air_defense()
            )
        } else {
            format!("{}/{}", ut.defense, ut.close_defense)
        };
        unit_lines.push(Line::from(vec![
            Span::styled("⚔  ", Style::default().fg(Color::LightRed)),
            Span::raw(format!("{:<8} ", atk_str)),
            Span::styled("🛡  ", Style::default().fg(Color::Rgb(120, 190, 255))),
            Span::raw(format!("{:<8} ", def_str)),
            Span::raw("⚡ "),
            Span::styled(
                format!("{}", ut.initiative),
                Style::default().fg(Color::Rgb(255, 220, 95)),
            ),
        ]));

        // Line 7: Maneuver & tactical stats (Move/Recon, Range, Spotting, Entrenchment)
        let mov_str = if ut.has_recon_move()
            && !u.has_moved
            && u.movement_left > 0
            && u.movement_left < ut.movement
        {
            format!("{}/{}", u.movement_left, ut.movement)
        } else {
            format!("{}", ut.movement)
        };
        unit_lines.push(Line::from(vec![
            Span::raw("🥾 "),
            Span::styled(
                format!("{:<3} ", mov_str),
                Style::default().fg(Color::LightGreen),
            ),
            Span::raw("🎯 "),
            Span::styled(
                format!("{:<3} ", ut.range),
                Style::default().fg(Color::LightRed),
            ),
            Span::raw("👀 "),
            Span::styled(
                format!("{:<3} ", ut.spotting),
                Style::default().fg(Color::Cyan),
            ),
            Span::raw("🧱 "),
            Span::styled(
                format!("{}", u.entrenchment),
                Style::default().fg(Color::Rgb(225, 195, 120)),
            ),
        ]));

        // Organic transport stats line (always visible when unit has a transport, highlighted when embarked!)
        if let Some(tr) = game.unit_transport_type(u) {
            let tr_style = if u.embarked {
                Style::default()
                    .fg(Color::Rgb(255, 205, 75))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Rgb(205, 175, 100))
            };
            let tag = if u.embarked { "AKTYW." } else { "got." };
            let armor = if tr.is_hard_target { "CIĘŻ" } else { "LEK" };
            let mut tr_spans = vec![
                Span::styled(format!("▤ {} ({}) ", tr.short, tag), tr_style),
                Span::styled(
                    format!("🥾 {} ", tr.movement),
                    Style::default().fg(Color::LightGreen),
                ),
                Span::styled(
                    format!(
                        "🛡  {}/{}/{} ",
                        tr.defense,
                        tr.close_defense,
                        tr.effective_air_defense()
                    ),
                    Style::default().fg(Color::Rgb(120, 190, 255)),
                ),
                Span::styled(
                    armor,
                    Style::default().fg(if tr.is_hard_target {
                        Color::Rgb(245, 165, 85)
                    } else {
                        Color::Gray
                    }),
                ),
            ];
            if tr.soft_attack > 0 || tr.hard_attack > 0 {
                tr_spans.push(Span::styled(
                    format!(" ⚔  {}/{}", tr.soft_attack, tr.hard_attack),
                    Style::default().fg(Color::LightRed),
                ));
            }
            unit_lines.push(Line::from(tr_spans));
        }

        // Line 8 & 9: Compact single-line action hints for player units
        if u.side == Side::Player {
            let mut action_spans = Vec::new();
            if let Some(rc) = game.reinforce_cost(u.id, false) {
                let ec = game.reinforce_cost(u.id, true).unwrap_or(rc);
                action_spans.push(Span::styled(
                    format!("[r] {}P  [e] {}P", rc, ec),
                    Style::default().fg(Color::Rgb(255, 220, 95)),
                ));
            }
            if u.transport_id.is_some() {
                if !action_spans.is_empty() {
                    action_spans.push(Span::styled(" │ ", Style::default().fg(Color::DarkGray)));
                }
                action_spans.push(Span::styled(
                    if u.embarked { "[m] Wyładuj" } else { "[m] Załaduj" },
                    Style::default()
                        .fg(Color::Rgb(255, 205, 85))
                        .add_modifier(Modifier::BOLD),
                ));
            }
            if !game.upgrade_options(u.id).is_empty() {
                if !action_spans.is_empty() {
                    action_spans.push(Span::styled(" │ ", Style::default().fg(Color::DarkGray)));
                }
                action_spans.push(Span::styled(
                    "[u] Ulepsz",
                    Style::default().fg(Color::LightGreen),
                ));
            }
            if !action_spans.is_empty() {
                unit_lines.push(Line::from(Span::styled(
                    "─────────────────────────────────",
                    Style::default().fg(Color::DarkGray),
                )));
                unit_lines.push(Line::from(action_spans));
            }
        }
    } else {
        unit_lines.push(Line::from(Span::styled(
            "Brak jednostki na tym polu.",
            Style::default().fg(Color::DarkGray),
        )));
        unit_lines.push(Line::from(""));
        unit_lines.push(Line::from("Kliknij jednostkę lub naciśnij [n]."));
    }
    frame.render_widget(
        Paragraph::new(unit_lines)
            .block(rounded_block(" 🎖  Jednostka ", Color::Rgb(110, 125, 140))),
        chunks[2],
    );

    let mut combat_lines = Vec::new();
    if let Some(sel_id) = app.selected_unit_id {
        if app.attackable_hexes.contains(&h) {
            let preview_opt = game
                .unit_at_exact_layer(h, app.air_layer)
                .filter(|u| u.side == Side::Enemy)
                .and_then(|d| game.preview_combat(sel_id, d.id))
                .or_else(|| {
                    game.unit_at_exact_layer(h, !app.air_layer)
                        .filter(|u| u.side == Side::Enemy)
                        .and_then(|d| game.preview_combat(sel_id, d.id))
                });
            if let Some(p) = preview_opt {
                combat_lines.push(Line::from(Span::styled(
                    "⚔  PRZEWIDYWANY WYNIK WALKI",
                    Style::default()
                        .fg(Color::LightRed)
                        .add_modifier(Modifier::BOLD),
                )));
                    combat_lines.push(Line::from(vec![
                        Span::raw("Twoje straty: "),
                        Span::styled(
                            format!("-{}", p.expected_attacker_loss),
                            Style::default()
                                .fg(Color::LightRed)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::raw(" │ Wróg: "),
                        Span::styled(
                            format!("-{}", p.expected_defender_loss),
                            Style::default()
                                .fg(Color::LightGreen)
                                .add_modifier(Modifier::BOLD),
                        ),
                    ]));
                    let aura_txt = if p.attacker_aura > 0 || p.defender_aura > 0 {
                        format!(" │ ✦ +{} / +{}", p.attacker_aura, p.defender_aura)
                    } else {
                        String::new()
                    };
                    combat_lines.push(Line::from(format!(
                        "Teren: {:+} │ Okop.: {}{}",
                        p.terrain_bonus, p.entrenchment, aura_txt
                    )));
                    let art_visible = p
                        .support_artillery_id
                        .and_then(|aid| game.unit_by_id(aid))
                        .map(|a| game.is_visible_to_player(a.pos))
                        .unwrap_or(false);
                    if art_visible {
                        combat_lines.push(Line::from(Span::styled(
                            format!("✹ Wsparcie artylerii obrońcy (-{})!", p.expected_support_loss),
                            Style::default()
                                .fg(Color::Rgb(255, 165, 65))
                                .add_modifier(Modifier::BOLD),
                        )));
                    } else if p.defender_trapped {
                        combat_lines.push(Line::from(Span::styled(
                            "🏳 Wróg okrążony — brak drogi odwrotu!",
                            Style::default()
                                .fg(Color::Rgb(255, 220, 85))
                                .add_modifier(Modifier::BOLD),
                        )));
                    } else {
                        combat_lines.push(Line::from(if p.retaliates {
                            "Wróg odpowie ogniem!"
                        } else {
                            "Ostrzał bez kontrataku!"
                        }));
                    }
            }
        }
    }
    if combat_lines.is_empty() {
        combat_lines.push(Line::from(Span::styled(
            "Wybierz jednostkę i najedź na",
            Style::default().fg(Color::DarkGray),
        )));
        combat_lines.push(Line::from(Span::styled(
            "wroga (czerwone pole), aby",
            Style::default().fg(Color::DarkGray),
        )));
        combat_lines.push(Line::from(Span::styled(
            "zobaczyć prognozę starcia.",
            Style::default().fg(Color::DarkGray),
        )));
    }
    frame.render_widget(
        Paragraph::new(combat_lines)
            .wrap(Wrap { trim: true })
            .block(rounded_block(
                " ⚔  Prognoza Walki ",
                if app.attackable_hexes.contains(&h) {
                    Color::LightRed
                } else {
                    Color::Rgb(110, 125, 140)
                },
            )),
        chunks[3],
    );

    let log_height = chunks[4].height.saturating_sub(2) as usize;
    let start = game.log.len().saturating_sub(log_height.max(1));
    let log_lines: Vec<Line> = game.log[start..]
        .iter()
        .map(|s| Line::from(Span::styled(s.clone(), Style::default().fg(Color::Gray))))
        .collect();
    frame.render_widget(
        Paragraph::new(log_lines)
            .wrap(Wrap { trim: true })
            .block(rounded_block(" 📜 Dziennik ", Color::Rgb(110, 125, 140))),
        chunks[4],
    );
    mm_inner
}

fn minimap_pixel_rgb(
    app: &App,
    game: &GameState,
    hex: Hex,
    vis_cols: i32,
    vis_rows: i32,
) -> (u8, u8, u8) {
    let visible = game.is_visible_to_player(hex);
    let explored = game.is_explored_by_player(hex);

    // Cursor pixel stands out brightly
    if hex == app.cursor {
        return (255, 240, 110);
    }

    // Visible / friendly units
    if let Some(u) = game.unit_at(hex) {
        if u.side == Side::Player {
            return if u.is_core {
                (80, 180, 255)
            } else {
                (145, 215, 240)
            };
        } else if visible {
            return (255, 75, 75);
        }
    }

    // Objectives (victory hexes in gold/owner tint)
    if explored {
        if let Some(obj) = game.objectives.get(&hex) {
            if obj.is_victory_hex {
                return match obj.owner {
                    Some(Side::Player) => (90, 235, 130),
                    Some(Side::Enemy) => (255, 195, 55),
                    None => (240, 240, 240),
                };
            }
        }
    }

    // Base terrain / FoW color
    let mut rgb = if !explored {
        (16, 18, 24)
    } else {
        let base = match game.terrain_at(hex) {
            TerrainType::Clear => (46, 74, 46),
            TerrainType::Forest => (24, 92, 38),
            TerrainType::Hill => (118, 98, 54),
            TerrainType::Mountain => (108, 108, 120),
            TerrainType::Town => (135, 104, 74),
            TerrainType::City => (165, 128, 88),
            TerrainType::Fort => (150, 82, 125),
            TerrainType::River => (35, 105, 185),
            TerrainType::Bridge => (175, 140, 75),
            TerrainType::Swamp => (38, 88, 82),
            TerrainType::Road => (108, 94, 68),
            TerrainType::Water => (22, 68, 138),
            TerrainType::Airfield => (142, 152, 168),
        };
        if visible { base } else { dim_rgb(base) }
    };

    // Subtle viewport rectangle outline showing what's currently on screen
    let c0 = app.camera_col;
    let c1 = (app.camera_col + vis_cols - 1).min(game.width as i32 - 1);
    let r0 = app.camera_row;
    let r1 = (app.camera_row + vis_rows - 1).min(game.height as i32 - 1);
    let on_vp_edge = ((hex.col == c0 || hex.col == c1) && hex.row >= r0 && hex.row <= r1)
        || ((hex.row == r0 || hex.row == r1) && hex.col >= c0 && hex.col <= c1);
    if on_vp_edge {
        rgb = blend_rgb(rgb, (235, 240, 250), 0.35);
    }

    rgb
}

fn render_minimap(
    buf: &mut Buffer,
    area: Rect,
    app: &App,
    game: &GameState,
    vis_cols: i32,
    vis_rows: i32,
) {
    if area.width == 0 || area.height == 0 || game.width == 0 || game.height == 0 {
        return;
    }

    let disp_w = (game.width as u16).min(area.width) as usize;
    let disp_h_cells = ((game.height.div_ceil(2)) as u16).min(area.height) as usize;
    let off_x = (area.width as usize).saturating_sub(disp_w) / 2;
    let off_y = (area.height as usize).saturating_sub(disp_h_cells) / 2;

    for cy in 0..disp_h_cells {
        let top_row = ((cy * 2) * game.height) / (disp_h_cells * 2);
        let bot_row = ((cy * 2 + 1) * game.height) / (disp_h_cells * 2);
        let has_bot = bot_row < game.height && (cy * 2 + 1) < game.height.max(disp_h_cells * 2);

        for cx in 0..disp_w {
            let col = (cx * game.width) / disp_w;
            let top_rgb = minimap_pixel_rgb(
                app,
                game,
                Hex::new(col as i32, top_row.min(game.height - 1) as i32),
                vis_cols,
                vis_rows,
            );
            let bot_rgb = if has_bot && bot_row < game.height {
                minimap_pixel_rgb(
                    app,
                    game,
                    Hex::new(col as i32, bot_row as i32),
                    vis_cols,
                    vis_rows,
                )
            } else {
                (12, 14, 18)
            };

            let x = area.x + (off_x + cx) as u16;
            let y = area.y + (off_y + cy) as u16;
            if x < area.x + area.width && y < area.y + area.height {
                let cell = &mut buf[(x, y)];
                cell.set_char('▀');
                cell.set_fg(Color::Rgb(top_rgb.0, top_rgb.1, top_rgb.2));
                cell.set_bg(Color::Rgb(bot_rgb.0, bot_rgb.1, bot_rgb.2));
            }
        }
    }
}

fn draw_purchase_modal(frame: &mut Frame, app: &App) {
    let area = centered_rect(74, 70, frame.area());
    frame.render_widget(Clear, area);

    let Some(g) = &app.game else { return };
    let units = g.purchasable_units(Side::Player);
    let deploy_str = app
        .purchase_deploy_hex
        .map(|h| format!("({}, {})", h.col, h.row))
        .unwrap_or_else(|| "-".to_string());

    let items: Vec<ListItem> = units
        .iter()
        .enumerate()
        .map(|(i, ut)| {
            let selected = i == app.purchase_index;
            let can_afford = g.player_prestige >= ut.cost;
            let prefix = if selected { "◆ " } else { "  " };
            let style = if selected {
                Style::default()
                    .fg(if can_afford { Color::Yellow } else { Color::LightRed })
                    .add_modifier(Modifier::BOLD)
            } else if can_afford {
                Style::default().fg(Color::White)
            } else {
                Style::default().fg(Color::DarkGray)
            };
            ListItem::new(Line::from(Span::styled(
                format!(
                    "{}{} {:<23} {:>4}P │ Ruch:{} Zas:{} At:{}/{} Obr:{} Wzr:{}",
                    prefix,
                    ut.class.icon_for(g.campaign.meta.theme),
                    ut.name,
                    ut.cost,
                    ut.movement,
                    ut.range,
                    ut.soft_attack,
                    ut.hard_attack,
                    ut.defense,
                    ut.spotting
                ),
                style,
            )))
        })
        .collect();

    let core_u = g.player_core_count();
    let recruit_kind = if core_u < MAX_CORE_UNITS {
        "RDZEŃ"
    } else {
        "POMOCN."
    };
    let title = format!(
        " Werbunek — Prestiż: {} │ Rdzeń: {}/{} (nowy: {}) │ Punkt: {} ",
        g.player_prestige, core_u, MAX_CORE_UNITS, recruit_kind, deploy_str
    );
    let list = List::new(items).block(rounded_block(title, Color::Rgb(255, 215, 85)));
    frame.render_widget(list, area);
}

fn draw_upgrade_modal(frame: &mut Frame, app: &App) {
    let area = centered_rect(66, 50, frame.area());
    frame.render_widget(Clear, area);

    let (Some(g), Some(uid)) = (&app.game, app.upgrade_unit_id) else {
        return;
    };
    let opts = g.upgrade_options(uid);

    let items: Vec<ListItem> = opts
        .iter()
        .enumerate()
        .map(|(i, (tid, cost))| {
            let ut = g.unit_type(tid);
            let selected = i == app.upgrade_index;
            let afford = g.player_prestige >= *cost;
            let style = if selected {
                Style::default()
                    .fg(if afford { Color::Yellow } else { Color::LightRed })
                    .add_modifier(Modifier::BOLD)
            } else if afford {
                Style::default().fg(Color::White)
            } else {
                Style::default().fg(Color::DarkGray)
            };
            ListItem::new(Line::from(Span::styled(
                format!(
                    "{}▸ {} {:<23} {:>4}P │ Ruch:{} At:{}/{} Obr:{}",
                    if selected { "◆ " } else { "  " },
                    ut.class.icon_for(g.campaign.meta.theme),
                    ut.name,
                    cost,
                    ut.movement,
                    ut.soft_attack,
                    ut.hard_attack,
                    ut.defense
                ),
                style,
            )))
        })
        .collect();

    let title = format!(
        " Ulepszenie jednostki — Prestiż: {} (Enter: Ulepsz, Esc: Zamknij) ",
        g.player_prestige
    );
    frame.render_widget(
        List::new(items).block(rounded_block(title, Color::LightGreen)),
        area,
    );
}

fn draw_help_modal(frame: &mut Frame, page: usize) {
    let area = centered_rect(82, 86, frame.area());
    frame.render_widget(Clear, area);

    let tabs = [
        "1:Sterow.",
        "2:Walka",
        "3:Dyst./Lotn.",
        "4:Teren",
        "5:Prestiż",
        "6:Kampania",
        "7:Taktyka",
    ];

    let mut tab_spans = Vec::new();
    for (i, label) in tabs.iter().enumerate() {
        if i == page {
            tab_spans.push(Span::styled(
                format!(" {} ", label),
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Rgb(255, 215, 85))
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            tab_spans.push(Span::styled(
                format!(" {} ", label),
                Style::default().fg(Color::Gray),
            ));
        }
        tab_spans.push(Span::raw(" "));
    }

    let mut lines = vec![
        Line::from(tab_spans),
        Line::from(Span::styled(
            "────────────────────────────────────────────────────────────────────────────",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let sec = Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD);
    let hi = Style::default()
        .fg(Color::Rgb(255, 220, 95))
        .add_modifier(Modifier::BOLD);

    match page {
        0 => {
            lines.extend([
                Line::from(Span::styled("STEROWANIE (KLAWIATURA I MYSZ):", sec)),
                Line::from("  Mysz (LPM / PPM) — LPM wybierz / ruch / atak (i skok na minimapie); PPM odznacz"),
                Line::from("  Strzałki / hjkl  — przesuwanie kursora po mapie"),
                Line::from("  Enter / Spacja   — wybór jednostki / ruch (cyjan) / atak (czerwony)"),
                Line::from("  n / Tab          — przejście do kolejnej jednostki z wolną akcją"),
                Line::from("  z / Backspace    — cofnij ostatni ruch (niemożliwe po zasadzce lub ataku)"),
                Line::from("  r / e            — uzupełnienia regularne / elitarne (za prestiż)"),
                Line::from("  u                — ulepszenie jednostki lub zakup/ulepszenie transportu przy bazie"),
                Line::from("  s                — uzupełnienie amunicji i paliwa (darmowe, zużywa turę)"),
                Line::from("  m                — wsiądź/wysiądź z transportu organicznego (Sztab: zakup transportu)"),
                Line::from("  a                — przełącz warstwę mapy: Ziemia ↔ Powietrze (gdy jest lotnictwo)"),
                Line::from("  p                — werbunek nowej jednostki na wolnym punkcie mobilizacji"),
                Line::from("  t                — start bitwy (z Fazy Rozstawienia) lub zakończenie tury"),
                Line::from("  F5 / Shift+S     — zapisz grę (w bitwie i w Sztabie)   F9 / Shift+L — wczytaj"),
                Line::from("  f                — przełącz Mgłę Wojny   g — Grafika/Tekst   +/- / 0 — Zoom GFX"),
                Line::from("  Esc              — odznacz   q / Ctrl+Q — powrót do menu (Ctrl+Q w menu = wyjście)"),
                Line::from(""),
                Line::from(Span::styled("IKONY NA MAPIE I W INSPEKTORZE:", sec)),
                Line::from("  Klasy:      ♟ Piechota  ♛ Elita  ⌖ Zwiad  ♞ Kawaleria  ✹ Artyleria  ♜ Fort"),
                Line::from("              ▣ Pancerne  ⚓ Flota  ✛ Plot.  ▲ Myśliwiec  ▼ Bombowiec  ▤ Transport"),
                Line::from("  Kropka ● :  zielona = ruch │ purpurowa = zwiad │ czerwona = atak │ brak = koniec"),
                Line::from("  Gwiazda ★ : 1★ brąz  │  2★ srebro  │  3★ złoto  │  4★ cyjan  │  5★ purpura"),
                Line::from("  Statystyki: 🧱 Okopanie  🥾 Ruch  🎯 Zasięg  👀 Wzrok  ⛽ Paliwo  📦 Zaopatrz."),
                Line::from("              ⚔  Atak (M/T/L)  🛡  Obrona (O/B/L)  ⚡ Inicjatywa"),
                Line::from("  HUD i mapa: ⏳ Tura  ⭐ Cel  🟢 Akcje  👑 Rdzeń  💰 Prestiż  ☀/🌧 Pogoda"),
            ]);
        }
        1 => {
            lines.extend([
                Line::from(Span::styled("ZASADY WALKI — ATAK, OBRONA I INICJATYWA:", sec)),
                Line::from(""),
                Line::from(vec![
                    Span::styled("⚔  Atak miękki / twardy / lotniczy (M/T/L): ", hi),
                    Span::raw("zależy od klasy celu w Inspektorze."),
                ]),
                Line::from("  • Miękki (M): przeciw oddziałom LEKKIM; Twardy (T): przeciw opancerzonym (CIĘŻKA)."),
                Line::from("  • Lotniczy (L): przeciw samolotom (aktywnie atakują: lotnictwo, Plot. ✛ i okręty)."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("🛡  Obrona otwarta / bliska / lotnicza (O/B/L): ", hi),
                    Span::raw("zależy od TERENU i rodzaju ataku."),
                ]),
                Line::from("  • Otwarta (O): Równina, Wzgórze, Trakt, Most, Rzeka, Góry, Lotnisko."),
                Line::from("  • Bliska (B): Las, Miasteczko, Miasto, Fort, Bagno; Lotnicza (L): przed nalotem."),
                Line::from("  • Do obrony bazowej dodaje się: bonus terenu + okopanie (🧱) + gwiazdki (★)."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("⚡ Inicjatywa (kolejność ognia): ", hi),
                    Span::raw("strona z WYŻSZĄ inicjatywą strzela PIERWSZA!"),
                ]),
                Line::from("  • Straty zadane w pierwszej salwie natychmiast osłabiają kontratak przeciwnika."),
                Line::from("  • Okopany obrońca (🧱 ≥ 1) otrzymuje premię +1 do inicjatywy."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("★  Doświadczenie, Siła i Amunicja: ", hi),
                    Span::raw("każde 100 pkt = 1★ (maks. 5★)."),
                ]),
                Line::from("  • Każda gwiazdka daje +1 do ataku, obrony i inicjatywy. Siła (1–15) skaluje ogień."),
                Line::from("  • Atak i kontratak zużywają po 1 szt. amunicji; brak amunicji = brak kontrataku!"),
                Line::from("  • Odwrót i poddanie (↩ / 🏳): rozbity obrońca cofa się o 1 heks; okrążony bez drogi"),
                Line::from("    odwrotu PODDAJE SIĘ, dając atakującemu premię prestiżu!"),
                Line::from("  • Aura dowodzenia/wsparcia (✦ AURA +X): specjalne oddziały dowódcze lub wsparcia"),
                Line::from("    (cyjanowa ramka / ✦ na żetonie) dają sąsiadom (odl. 1) +X do ataku i obrony."),
            ]);
        }
        2 => {
            lines.extend([
                Line::from(Span::styled("DYSTANS, WSPARCIE ARTYLERII, OKOPANIE I ZASADZKI:", sec)),
                Line::from(""),
                Line::from(vec![
                    Span::styled("🎯 Atak z dystansu (zasięg ≥ 2): ", hi),
                    Span::raw("ogień pośredni z bezpiecznej odległości."),
                ]),
                Line::from("  • Obrońca NIE odpowiada ogniem (brak kontrataku, chyba że sam ma taki zasięg)."),
                Line::from("  • Ostrzał artyleryjski niszczy umocnienia (-1 🧱 okopania) i PRZYGWOŻDŻA cel"),
                Line::from("    (osłabia siłę ognia trafionego oddziału do końca tej tury — idealne przed szturmem!)."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("✹ / ⚓ Defensywne wsparcie i ostrzał z morza: ", hi),
                    Span::raw("ogień zaporowy z lądu i wody!"),
                ]),
                Line::from("  • Przy ataku Z BLISKA (zasięg 1) najsilniejsza sąsiednia jednostka dystansowa (zasięg ≥2:"),
                Line::from("    artyleria, okręt lub łucznicy/procarze) z amunicją > 0 strzela JAKO PIERWSZA!"),
                Line::from("  • Okręty wojenne (⚓) pływają po wodzie (koszt 1) i rzekach (koszt 2), ostrzeliwują"),
                Line::from("    brzeg z dystansu (niszcząc okopanie -1 🧱 i przygwożdżając cel), nie zajmują lądu."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("✈  Lotnictwo, Paliwo (⛽), Lotniska (A) i Lotniskowce: ", hi),
                    Span::raw("druga warstwa mapy ([a])!"),
                ]),
                Line::from("  • Klawisz [a] przełącza warstwę Ziemia ↔ Powietrze (samolot może stać nad jednostką lądową)."),
                Line::from("  • Statystyki ⚔ M/T/L i 🛡 O/B/L: jednostki lądowe bronią się przed nalotem (L), ale tylko"),
                Line::from("    lotnictwo, Obrona Plot. (✛) i wybrane okręty mogą aktywnie atakować samoloty!"),
                Line::from("  • Paliwo (⛽): samoloty zużywają paliwo w locie (brak = rozbicie!). Samoloty naziemne"),
                Line::from("    tankują na Lotnisku (A), a pokładowe [POKŁAD.] także nad/obok Lotniskowca [LOTNISK.]!"),
                Line::from("  • Pojazdy lądowe i transporty z paliwem (⛽) stają w miejscu przy 0 (nie rozbijają się)"),
                Line::from("    — uzupełnisz ich paliwo i amunicję klawiszem [s] (zależnie od zaopatrzenia)."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("▤ Transport organiczny ([m] Załaduj/Wyładuj): ", hi),
                    Span::raw("szybki przerzut piechoty i dział!"),
                ]),
                Line::from("  • Kliknięcie złotego pola zasięgu automatycznie ładuje jednostkę do transportu."),
                Line::from("  • Załadowana jednostka NIE może atakować i w obronie używa słabszego pancerza transportu"),
                Line::from("    (wpadnięcie ciężarówką w zasadzkę grozi rozbiciem!) — wysiadaj klawiszem [m]!"),
                Line::from("  • Artyleria i Plot. holowane w transporcie nie mogą strzelać w tej samej turze po ruchu."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("🧱 Okopywanie i redukcja okopania: ", hi),
                    Span::raw("brak ruchu w turze daje +1 🧱 (do limitu terenu)."),
                ]),
                Line::from("  • Każdy udany atak zadający straty (lub ostrzał artylerii) zmniejsza okopanie o 1."),
                Line::from(""),
                Line::from(vec![
                    Span::styled("⚠  Zasadzki (Mgła Wojny): ", hi),
                    Span::raw("wejście na pole z ukrytym wrogiem zatrzymuje ruch!"),
                ]),
                Line::from("  • Ukryty wróg wykonuje darmowy atak z zaskoczenia BEZ kontrataku z Twojej strony."),
                Line::from("  • Ruchu zakończonego zasadzką NIE MOŻNA cofnąć klawiszem [z]. Wysyłaj zwiad przodem!"),
            ]);
        }
        3 => {
            lines.extend([
                Line::from(Span::styled("TEREN, KOSZTY RUCHU I OBRONA:", sec)),
                Line::from("  Teren             Obrona  Okop.  ♟ Piech.  ⌖ Lekkie  ♞ Mobil.  ✹ Art."),
                Line::from("  🌿 Równina/Trakt    +0      1        1         1         1        1"),
                Line::from("  🌉 Most             +0      1        1         1         1        1"),
                Line::from("  🌲 Las (bliska)     +2      3        2         1         3        3"),
                Line::from("  ⛰  Wzgórze (+1 👀)  +2      3        2         2         2        2"),
                Line::from("  🏘  Miasteczko       +3      4        1         1         1        1"),
                Line::from("  🏙  Miasto (bliska)  +4      5        1         1         1        1"),
                Line::from("  🏰 Fort / Umocn.    +5      6        1         1         1        1"),
                Line::from("  🌊 Rzeka            -2      1     2(STOP)   2(STOP)   2(STOP)    ×"),
                Line::from("  🪴 Bagno (bliska)   +1      2        3         2         4        4"),
                Line::from("  ✈  Lotnisko (A)     +0      1        1         1         1        1  (baza lotnicza)"),
                Line::from(""),
                Line::from(Span::styled("KLUCZOWE ZASADY MANEWRU I MGŁY WOJNY:", sec)),
                Line::from("  • Rzeka (🌊): zatrzymuje ruch większości oddziałów (kara -2 obrony w nurcie) i blokuje"),
                Line::from("    ciężki sprzęt/artylerię — walcz o kontrolę nad mostami (🌉)!"),
                Line::from("  • Strefa Kontroli (ZoC): wejście na pole sąsiadujące z wrogiem kończy ruch."),
                Line::from("  • Zwiad (⌖): może poruszać się wieloetapowo w jednej turze, aż wyczerpie punkty ruchu!"),
                Line::from("  • Pogoda (☀/☁/🌧/🟤/❄): deszcz, błoto i śnieg ograniczają wzrok, ruch poza drogami i atak."),
                Line::from("  • Zaopatrzenie (📦): 1 sąsiedni wróg ogranicza uzupełnienia do 50%; ≥2 wrogów = blokada (0%)."),
                Line::from("  • Mgła Wojny (🌫): lasy, miasta i góry zasłaniają linię wzroku (LOS). [f] przełącza FoW."),
            ]);
        }
        4 => {
            lines.extend([
                Line::from(Span::styled("💰 PRESTIŻ — SKĄD GO BRAĆ:", sec)),
                Line::from("  • Pula startowa kampanii + stały dochód na początku każdej tury."),
                Line::from("  • Zdobywanie celów strategicznych (⭐) i punktów kluczowych (⚑) na mapie."),
                Line::from("  • Zwycięstwo w bitwie: Wielkie Zwycięstwo +150, Zwykłe Zwycięstwo +80."),
                Line::from("  • Rozwiązanie oddziału w Sztabie Kampanii [x]: zwrot 30% kosztu jednostki."),
                Line::from(""),
                Line::from(Span::styled("NA CO WYDAWAĆ PRESTIŻ (W BITWIE I W SZTABIE HQ):", sec)),
                Line::from(vec![
                    Span::styled("  [r] Uzupełnienia regularne: ", hi),
                    Span::raw("przywraca siłę do 10/10 i amunicję; tańsze, ale"),
                ]),
                Line::from("      proporcjonalnie rozcieńcza zdobyte doświadczenie (gwiazdki)."),
                Line::from(vec![
                    Span::styled("  [e] Uzupełnienia elitarne: ", hi),
                    Span::raw("kosztuje 1,5× więcej, ale ZACHOWUJE 100% doświadczenia!"),
                ]),
                Line::from("      Idealne dla doświadczonych weteranów (2★–5★)."),
                Line::from(vec![
                    Span::styled("  [u] Ulepszenie / Przezbrojenie: ", hi),
                    Span::raw("zmienia oddział na silniejszy lub specjalistyczny"),
                ]),
                Line::from("      wariant w jego ścieżce rozwoju Z ZACHOWANIEM GWIAZDEK! Koszt: różnica + 40."),
                Line::from("      W Sztabie dostępne zawsze; w trakcie bitwy wymaga stania przy bazie (⛺)."),
                Line::from(vec![
                    Span::styled("  [o] Przepełnienie weteranów (Sztab HQ): ", hi),
                    Span::raw("zwiększa siłę powyżej 10 (do 10 + ★, max 15)!"),
                ]),
                Line::from("      Każdy pkt powyżej 10 (kolor cyjan) daje proporcjonalnie większą siłę ognia i zapas"),
                Line::from("      wytrzymałości w kolejnej bitwie. Dostępne tylko dla weteranów z min. 1★ w Sztabie."),
                Line::from(vec![
                    Span::styled("  [p] Werbunek nowej jednostki: ", hi),
                    Span::raw("kupuje nowy oddział na wolnym punkcie mobilizacji (⛺)."),
                ]),
                Line::from("      Uwaga: w trakcie bitwy [r], [e], [u], [s] wymagają, by oddział jeszcze nie działał."),
            ]);
        }
        5 => {
            lines.extend([
                Line::from(Span::styled("👑 ARMIA RDZENIOWA vs 🛡  JEDNOSTKI POMOCNICZE:", sec)),
                Line::from("  • 👑 RDZEŃ (złoty numer siły na heksie, limit 15 — licznik 👑 X/15 na HUD):"),
                Line::from("    To Twoja stała armia. Ocalałe oddziały przechodzą do Sztabu Kampanii (HQ)"),
                Line::from("    i walczą w kolejnych bitwach ze wszystkimi gwiazdkami, ulepszeniami i przepełnieniem!"),
                Line::from("    Stracony oddział rdzeniowy znika na stałe — chroń swoich weteranów."),
                Line::from("  • 🛡  POMOCN. (srebrno-szary numer siły na heksie):"),
                Line::from("    Oddziały przydzielone tylko na bieżący scenariusz (wsparcie, posiłki turowe lub"),
                Line::from("    werbunek ponad limit 15). Po bitwie znikają — idealne do przełamywania frontu."),
                Line::from(""),
                Line::from(Span::styled("FAZA ROZSTAWIENIA, ROZGAŁĘZIENIA I ZAPIS GRY:", sec)),
                Line::from(vec![
                    Span::styled("  • 🎯 Faza rozstawienia: ", hi),
                    Span::raw("przed Turą 1 mapa podświetla fioletową strefę rozstawienia."),
                ]),
                Line::from("    Kliknij własną jednostkę, a potem inne pole strefy, aby ją przestawić lub zamienić"),
                Line::from("    miejscami z innym oddziałem. Naciśnij [t], aby rozpocząć właściwą bitwę!"),
                Line::from(vec![
                    Span::styled("  • 🔀 Rozgałęziona kampania: ", hi),
                    Span::raw("zdobycie celów (⭐) przed limitem daje Wielkie (+150 💰)"),
                ]),
                Line::from("    lub Zwykłe Zwycięstwo (+80 💰), które może kierować kampanię na różne kolejne bitwy."),
                Line::from("  • Posiłki turowe: nowe oddziały mogą wchodzić w trakcie bitwy (patrz 📜 Dziennik)."),
                Line::from("  • Rozwój technologii: w długich kampaniach nowoczesny sprzęt (np. czołgi, lotnictwo)"),
                Line::from("    odblokowuje się historycznie wraz z kolejnymi latami wojny."),
                Line::from("  • Misje specjalne (np. wielkie bitwy morskie): Twoja lądowa Armia Rdzeniowa odpoczywa"),
                Line::from("    bezpiecznie i wraca w pełnym składzie w kolejnej bitwie (z całym zdobytym prestiżem!)."),
                Line::from("  • Zapis/Odczyt: [F5]/[Shift+S] zapisuje bitwę lub Sztab; [F9]/[Shift+L] wczytuje."),
            ]);
        }
        _ => {
            lines.extend([
                Line::from(Span::styled("ZAAWANSOWANE MECHANIKI TAKTYCZNE:", sec)),
                Line::from(vec![
                    Span::styled("  ↩ / 🏳 Odwrót i poddanie się w kotle: ", hi),
                    Span::raw("dotyczy bezpośrednich szturmów (zasięg 1)."),
                ]),
                Line::from("    • Mocno rozbity mobilny obrońca cofa się o 1 pole (traci okopanie 🧱, dostaje +1"),
                Line::from("      przygwożdżenia i oddaje ważną pozycję!)."),
                Line::from("    • Jeśli wszystkie drogi odwrotu są zablokowane (zajęte lub w ZoC wroga), obrońca"),
                Line::from("      PODDAJE SIĘ natychmiast, dając atakującemu premię prestiżu (+25% kosztu, min. 25)!"),
                Line::from(vec![
                    Span::styled("  ⌖ / ♞ Ruch wieloetapowy zwiadu (Recon Move): ", hi),
                    Span::raw("jednostki [ZWIAD] (strzelcy ⌖ oraz lekka"),
                ]),
                Line::from("    kawaleria o wzroku 👀 ≥ 4; purpurowa kropka ● na mapie) poruszają się odcinkami,"),
                Line::from("    stopniowo odsłaniając Mgłę Wojny (zatrzymuje je dopiero ZoC wroga lub rzeka)."),
                Line::from(vec![
                    Span::styled("  📦 Zaopatrzenie i okrążenie: ", hi),
                    Span::raw("zależy od liczby wrogich jednostek sąsiadujących z Tobą:"),
                ]),
                Line::from("    • 0 wrogów = 100% (pełne uzupełnienia)  │  1 wróg = 50% (połowa siły/amunicji)"),
                Line::from("    • ≥2 wrogów = 0% (OKRĄŻENIE — całkowita blokada uzupełnień [r]/[e] i amunicji [s]!)."),
                Line::from(""),
                Line::from(Span::styled("POGODA I JEJ WPŁYW NA BITWĘ (ZMIENIA SIĘ MIĘDZY TURAMI, PROGNOZA '→' NA HUD):", sec)),
                Line::from("  Pogoda         Wzrok (👀)   Atak (⚔)   Ruch poza drogami i miastami (🥾)"),
                Line::from("  ☀  Słonecznie     0            0       brak kar"),
                Line::from("  ☁  Pochmurno     -1            0       brak kar"),
                Line::from("  🌧  Deszcz       -1           -1       +1 koszt dla artylerii i pancernych"),
                Line::from("  🟤 Błoto          0           -1       +1 dla kawalerii/artylerii/pancernych i na bagnie"),
                Line::from("  ❄  Śnieg         -1           -1       +1 koszt ruchu dla wszystkich jednostek"),
            ]);
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!(
            " Strona {}/7  │  [←/→ / 1–7 / LPM] Zmień stronę  │  [Esc / ? / PPM] Zamknij ",
            page + 1
        ),
        Style::default()
            .fg(Color::Black)
            .bg(Color::Gray)
            .add_modifier(Modifier::BOLD),
    )));

    let p = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(rounded_block(" 📖 Podręcznik Dowódcy — Pomoc ", Color::Cyan));
    frame.render_widget(p, area);
}

fn draw_scenario_end(frame: &mut Frame, app: &App) {
    let area = centered_rect(64, 58, frame.area());
    frame.render_widget(Clear, area);

    let Some(g) = &app.game else { return };
    let (headline, color, bonus) = match g.outcome {
        ScenarioOutcome::MajorVictory => ("🏆 WIELKIE ZWYCIĘSTWO! 🏆", Color::Rgb(255, 220, 95), 150),
        ScenarioOutcome::MinorVictory => ("⭐ ZWYCIĘSTWO! ⭐", Color::LightGreen, 80),
        ScenarioOutcome::Defeat => ("💀 PORAŻKA", Color::LightRed, 0),
        ScenarioOutcome::Ongoing => ("", Color::White, 0),
    };

    let has_next = g.next_scenario_index().is_some();
    let won = matches!(
        g.outcome,
        ScenarioOutcome::MajorVictory | ScenarioOutcome::MinorVictory
    );

    let mut lines = vec![
        Line::from(Span::styled(
            headline,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(format!("Bitwa: {} ({})", g.scenario.name, g.scenario.date)),
        Line::from(format!(
            "Ukończono w turze: {} / {}",
            g.turn.min(g.max_turns),
            g.max_turns
        )),
        Line::from(format!(
            "Prestiż po bitwie: {} (+{} premii za zwycięstwo)",
            g.player_prestige, bonus
        )),
        Line::from(""),
    ];

    if !g.scenario.historical_note.is_empty() {
        lines.push(Line::from(Span::styled(
            g.scenario.historical_note.clone(),
            Style::default().fg(Color::Gray),
        )));
        lines.push(Line::from(""));
    }

    let action_hint = if won && has_next {
        " [Enter / Klik] Przejdź do Sztabu Kampanii (ulepszenia i zakupy)   [r] Powtórz "
    } else if won {
        " GRATULACJE! Ukończono całą kampanię!  [Enter / Esc] Powrót do menu "
    } else {
        " [r] Powtórz bitwę   [Enter / Esc] Powrót do menu "
    };
    lines.push(Line::from(Span::styled(
        action_hint,
        Style::default()
            .fg(Color::Black)
            .bg(color)
            .add_modifier(Modifier::BOLD),
    )));

    let p = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(rounded_block(" Podsumowanie Bitwy ", color));
    frame.render_widget(p, area);
}

fn draw_confirm_modal(frame: &mut Frame, action: ConfirmAction) {
    let area = centered_rect(54, 28, frame.area());
    frame.render_widget(Clear, area);

    let (title, question, hint) = match action {
        ConfirmAction::QuitApp => (
            " ⚠  Wyjście z programu ",
            "Czy na pewno chcesz zamknąć BlitzTerm?",
            "Niezapisany postęp zostanie utracony (F5 zapisuje grę).",
        ),
        ConfirmAction::LeaveScenario => (
            " ⚠  Opuszczenie scenariusza ",
            "Czy na pewno chcesz wrócić do Menu Głównego?",
            "Niezapisany postęp bitwy zostanie utracony (F5 zapisuje grę).",
        ),
    };

    let lines = vec![
        Line::from(""),
        Line::from(Span::styled(
            question,
            Style::default()
                .fg(Color::Rgb(255, 220, 95))
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(hint, Style::default().fg(Color::Gray))),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                " [t / Enter] Tak ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightRed)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("     "),
            Span::styled(
                " [n / Esc] Nie, zostań ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::LightGreen)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
    ];

    let p = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(rounded_block(title, Color::LightRed));
    frame.render_widget(p, area);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
