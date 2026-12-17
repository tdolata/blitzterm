use super::*;
use super::map::{render_hex_map, render_minimap};

pub(super) fn draw_playing(frame: &mut Frame, app: &mut App, gfx: &mut GfxRenderer) {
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
                            g.weather.icon_for(g.active_theme()),
                            g.weather.label_for(g.active_theme()),
                            g.next_weather.icon_for(g.active_theme())
                        )
                    } else {
                        format!(
                            "{}{} │ ",
                            g.weather.icon_for(g.active_theme()),
                            g.weather.label_for(g.active_theme())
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
        Some((ut.class.icon_for(g.active_theme()), u.name.clone(), ut.name.clone(), col))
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


pub(super) fn star_tier_color(tier: i32) -> Color {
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
    let c = cur.clamp(0, max.max(0)) as usize;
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
        let theme = game.active_theme();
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
        let theme = game.active_theme();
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
        if ut.is_engineer {
            meta_spans.push(Span::styled(
                " [⛏ SAPERZY]",
                Style::default()
                    .fg(Color::Rgb(120, 235, 255))
                    .add_modifier(Modifier::BOLD),
            ));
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

        if u.side == Side::Player {
            let (can_move, can_attack) = game.unit_action_flags(u);
            unit_lines.push(Line::from(vec![
                Span::styled("Akcje ", Style::default().fg(Color::Gray)),
                Span::styled(
                    if can_move { "● Ruch ✓" } else { "○ Ruch ✗" },
                    Style::default()
                        .fg(if can_move {
                            if ut.has_recon_move() {
                                Color::Rgb(245, 95, 255)
                            } else {
                                Color::LightGreen
                            }
                        } else {
                            Color::DarkGray
                        })
                        .add_modifier(if can_move { Modifier::BOLD } else { Modifier::empty() }),
                ),
                Span::styled("  │  ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    if can_attack { "● Atak ✓" } else { "○ Atak ✗" },
                    Style::default()
                        .fg(if can_attack { Color::LightRed } else { Color::DarkGray })
                        .add_modifier(if can_attack { Modifier::BOLD } else { Modifier::empty() }),
                ),
            ]));
        }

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

        // Line 6: Combat stats (Attack M/T/L, Defense O/B/L, Initiative) including Hero bonuses
        let h_atk = u.hero_attack_bonus();
        let h_def = u.hero_defense_bonus();
        let h_ini = u.hero_initiative_bonus();
        let h_mov = u.hero_movement_bonus();
        let h_rng = u.hero_range_bonus();
        let h_spt = u.hero_spotting_bonus();
        let atk_str = if ut.air_attack > 0 {
            format!("{}/{}/{}", ut.soft_attack + h_atk, ut.hard_attack + h_atk, ut.air_attack + h_atk)
        } else {
            format!("{}/{}", ut.soft_attack + h_atk, ut.hard_attack + h_atk)
        };
        let def_str = if ut.air_defense.is_some() || ut.is_air() || ut.air_attack > 0 {
            format!(
                "{}/{}/{}",
                ut.defense + h_def,
                ut.close_defense + h_def,
                ut.effective_air_defense() + h_def
            )
        } else {
            format!("{}/{}", ut.defense + h_def, ut.close_defense + h_def)
        };
        unit_lines.push(Line::from(vec![
            Span::styled("⚔  ", Style::default().fg(Color::LightRed)),
            Span::raw(format!("{:<8} ", atk_str)),
            Span::styled("🛡  ", Style::default().fg(Color::Rgb(120, 190, 255))),
            Span::raw(format!("{:<8} ", def_str)),
            Span::raw("⚡ "),
            Span::styled(
                format!("{}", ut.initiative + h_ini),
                Style::default().fg(Color::Rgb(255, 220, 95)),
            ),
        ]));

        // Line 7: Maneuver & tactical stats (Move/Recon, Range, Spotting, Entrenchment)
        let eff_mov = if ut.movement > 0 { ut.movement + h_mov } else { 0 };
        let mov_str = if ut.has_recon_move()
            && !u.has_moved
            && u.movement_left > 0
            && u.movement_left < eff_mov
        {
            format!("{}/{}", u.movement_left, eff_mov)
        } else {
            format!("{}", eff_mov)
        };
        unit_lines.push(Line::from(vec![
            Span::raw("🥾 "),
            Span::styled(
                format!("{:<3} ", mov_str),
                Style::default().fg(Color::LightGreen),
            ),
            Span::raw("🎯 "),
            Span::styled(
                format!("{:<3} ", ut.range + h_rng),
                Style::default().fg(Color::LightRed),
            ),
            Span::raw("👀 "),
            Span::styled(
                format!("{:<3} ", ut.spotting + h_spt),
                Style::default().fg(Color::Cyan),
            ),
            Span::raw("🧱 "),
            Span::styled(
                format!("{}", u.entrenchment),
                Style::default().fg(Color::Rgb(225, 195, 120)),
            ),
        ]));

        if !u.heroes.is_empty() {
            let badges: Vec<&str> = u.heroes.iter().map(|h| h.short_badge()).collect();
            unit_lines.push(Line::from(vec![
                Span::styled(
                    "🏅 ",
                    Style::default()
                        .fg(Color::Rgb(255, 215, 85))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    badges.join(" "),
                    Style::default()
                        .fg(Color::Rgb(255, 225, 115))
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
        }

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
                    } else if p.engineer_assault {
                        combat_lines.push(Line::from(Span::styled(
                            "⛏ Saperzy: ignorują okopanie i Twardą Obronę!",
                            Style::default()
                                .fg(Color::LightCyan)
                                .add_modifier(Modifier::BOLD),
                        )));
                    } else if p.rugged_defense_chance > 0 {
                        combat_lines.push(Line::from(Span::styled(
                            format!("🛡  Ryzyko Twardej Obrony: {}%", p.rugged_defense_chance),
                            Style::default()
                                .fg(Color::Rgb(255, 175, 70))
                                .add_modifier(Modifier::BOLD),
                        )));
                    } else if p.can_overrun {
                        combat_lines.push(Line::from(Span::styled(
                            "⚡ Możliwe Przełamanie (Overrun)!",
                            Style::default()
                                .fg(Color::Rgb(255, 225, 85))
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

