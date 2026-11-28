use super::*;

pub(super) fn draw_main_menu(frame: &mut Frame, app: &mut App, gfx: &mut GfxRenderer) {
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

pub(super) fn draw_campaign_hq(frame: &mut Frame, app: &App) {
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
            let hero_tag = if cu.heroes.is_empty() {
                String::new()
            } else {
                format!(" 🏅 ×{}", cu.heroes.len())
            };
            ListItem::new(Line::from(Span::styled(
                format!(
                    "{}{} {:<21} [{:<16}] {:>2}/10 {}★{}",
                    prefix,
                    icon,
                    cu.name.chars().take(21).collect::<String>(),
                    ut_name.chars().take(16).collect::<String>(),
                    cu.strength,
                    stars,
                    hero_tag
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
                    if ut.is_engineer {
                        lines.push(Line::from(Span::styled(
                            "⛏ SAPERZY: ignorują okopanie i Twardą Obronę, +3 vs Fort, most pontonowy na rzece",
                            Style::default().fg(Color::LightCyan),
                        )));
                    }
                    if !cu.heroes.is_empty() {
                        let htxt: Vec<&str> = cu.heroes.iter().map(|h| h.label()).collect();
                        lines.push(Line::from(Span::styled(
                            format!("🏅 Odznaczenia: {}", htxt.join(" • ")),
                            Style::default()
                                .fg(Color::Rgb(255, 215, 85))
                                .add_modifier(Modifier::BOLD),
                        )));
                    }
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
            let list_h = (opts.len() as u16 + 2).clamp(5, 9);
            let sub = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(list_h), Constraint::Min(10)])
                .split(body[1]);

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
                    " Wybierz ulepszenie (↑/↓: Porównaj, Enter: Zatwierdź, Esc: Anuluj) ",
                    Color::LightGreen,
                )),
                sub[0],
            );

            let comp_lines = if let (Some(cu), Some((tid, _, _))) =
                (prog.core_army.get(app.hq_unit_idx), opts.get(app.hq_sub_idx))
            {
                if let (Some(from_ut), Some(to_ut)) =
                    (camp.unit_types.get(&cu.type_id), camp.unit_types.get(tid))
                {
                    build_upgrade_comparison_lines(from_ut, to_ut, camp.meta.theme)
                } else {
                    vec![]
                }
            } else {
                vec![]
            };
            frame.render_widget(
                Paragraph::new(comp_lines)
                    .wrap(Wrap { trim: true })
                    .block(rounded_block(" Porównanie parametrów ", Color::Cyan)),
                sub[1],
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

pub(super) fn draw_briefing(frame: &mut Frame, app: &App) {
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


pub(super) fn draw_scenario_end(frame: &mut Frame, app: &App) {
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

