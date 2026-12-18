use super::*;
use super::menu::{action_bar, begin_sheet, bold, centered_fixed, cols, fit, icon_cell, modal_block, pal, raise_sheet, st};

/// One row of a picker list: blue selection bar, icon, name, right-aligned cost (red if unaffordable).
fn pick_row(sel: bool, icon: char, name: &str, extra: Vec<Span<'static>>, cost: i32, prestige: i32, width: usize) -> Line<'static> {
    let extra_w: usize = extra.iter().map(|s| cols(&s.content)).sum();
    let afford = prestige >= cost;
    // Fixed 6-column cost cell keeps every row's columns aligned regardless of the price's digits.
    // Marker (1) + icon cell (4) + name + extra columns + cost (6).
    let name_w = width.saturating_sub(5 + extra_w + 6);
    let mut spans = vec![
        Span::styled(if sel { "▌" } else { " " }, st(pal::BLUE)),
        Span::styled(format!(" {}", icon_cell(icon)), st(if sel { pal::BLUE } else { pal::FADED })),
        Span::styled(
            fit(name, name_w),
            if !afford { st(pal::FADED) } else if sel { bold(pal::PAPER) } else { st(pal::PAPER) },
        ),
    ];
    spans.extend(extra);
    spans.push(Span::styled(format!(" {:>5}", cost), if afford { st(pal::BRASS) } else { bold(pal::RED) }));
    Line::from(spans).style(Style::default().bg(if sel { pal::ROW_SEL } else { pal::TABLE }))
}

/// Recruitment during a battle: the price list with key statistics, the selected unit's role and
/// one action named by what it does (or by what is missing).
pub(super) fn draw_purchase_modal(frame: &mut Frame, app: &App) {
    let Some(g) = &app.game else { return };
    begin_sheet(app);
    let units = g.purchasable_units(Side::Player);
    let screen = frame.area();
    // Border + padding (4), header (3), column titles (1), rows, detail (3), action bar (4).
    let want_h = units.len() as u16 + 15;
    let area = centered_fixed(96, want_h.min(screen.height.saturating_sub(2)), screen);
    frame.render_widget(Clear, area);
    let block = modal_block("Werbunek");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let theme = g.active_theme();
    let core_u = g.player_core_count();
    let joins = if core_u < MAX_CORE_UNITS { "armii rdzeniowej" } else { "sił pomocniczych (rdzeń pełny)" };
    let point = app
        .purchase_deploy_hex
        .and_then(|h| g.objectives.get(&h).map(|o| format!("{} ({}, {})", o.name, h.col, h.row)));

    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(2), Constraint::Length(3), Constraint::Length(4)])
        .split(inner);
    let mut head = vec![Line::from(vec![
        Span::styled("Prestiż ", st(pal::FADED)),
        Span::styled(g.player_prestige.to_string(), bold(pal::BRASS)),
        Span::styled("     Rdzeń ", st(pal::FADED)),
        Span::styled(format!("{}/{}", core_u, MAX_CORE_UNITS), bold(pal::PAPER)),
        Span::styled(format!("     Nowy oddział dołączy do {}", joins), st(pal::FADED)),
    ])];
    head.push(match &point {
        Some(p) => Line::from(vec![Span::styled("Punkt mobilizacji ", st(pal::FADED)), Span::styled(p.clone(), st(pal::PAPER))]),
        None => Line::from(Span::styled(
            "Brak wolnego punktu mobilizacji: zwolnij własny punkt ⛺ albo zdobądź nowy.",
            bold(pal::RED),
        )),
    });
    frame.render_widget(Paragraph::new(head), parts[0]);

    let w = parts[1].width as usize;
    let stat_cols = |a: &str, b: &str, c: &str, d: &str, e: &str| format!(" {:>4} {:>4} {:>8} {:>4} {:>5}", a, b, c, d, e);
    let header_stats = stat_cols("Ruch", "Zas.", "Atak M/T", "Obr.", "Wzrok");
    let stats_w = cols(&header_stats);
    let mut lines = vec![Line::from(Span::styled(
        format!("     {}{} {:>5}", fit("Oddział", w.saturating_sub(5 + stats_w + 6)), header_stats, "Koszt"),
        st(pal::FADED),
    ))];
    let visible = (parts[1].height as usize).saturating_sub(1).max(1);
    let start = if app.purchase_index >= visible { app.purchase_index + 1 - visible } else { 0 };
    app.pick_list.set(Some(ListHit {
        rows: Rect { y: parts[1].y + 1, height: parts[1].height.saturating_sub(1), ..parts[1] },
        first: start,
        per: 1,
    }));
    for (i, ut) in units.iter().enumerate().skip(start).take(visible) {
        let extra = vec![Span::styled(
            stat_cols(
                &ut.movement.to_string(),
                &ut.range.to_string(),
                &format!("{}/{}", ut.soft_attack, ut.hard_attack),
                &ut.defense.to_string(),
                &ut.spotting.to_string(),
            ),
            st(pal::FADED),
        )];
        lines.push(pick_row(i == app.purchase_index, ut.class.icon_for(theme), &ut.name, extra, ut.cost, g.player_prestige, w));
    }
    frame.render_widget(Paragraph::new(lines), parts[1]);

    // The selected unit's role, so the choice is not made on numbers alone.
    let sel = units.get(app.purchase_index);
    if let Some(ut) = sel {
        let mut tags = vec![
            ut.class.label_for(theme).to_lowercase(),
            if ut.is_hard_target { "cel ciężki".into() } else { "cel lekki".into() },
        ];
        if ut.has_recon_move() {
            tags.push("zwiad".into());
        }
        if ut.is_engineer {
            tags.push("saperzy".into());
        }
        let mut detail = vec![Line::from(vec![
            Span::styled(format!("{}  ", ut.name), bold(pal::PAPER)),
            Span::styled(tags.join(", "), st(pal::FADED)),
        ])];
        if !ut.description.is_empty() {
            detail.push(Line::from(Span::styled(ut.description.clone(), st(pal::FADED))));
        }
        frame.render_widget(
            Paragraph::new(detail)
                .wrap(Wrap { trim: true })
                .block(Block::default().borders(Borders::TOP).border_style(st(pal::RULE))),
            parts[2],
        );
    }

    let label = match sel {
        None => "Nic do werbunku".to_string(),
        Some(_) if point.is_none() => "Brak punktu mobilizacji".to_string(),
        Some(ut) if ut.cost > g.player_prestige => format!("Brakuje {} prestiżu", ut.cost - g.player_prestige),
        Some(ut) => format!("Zwerbuj za {}", ut.cost),
    };
    let ok = sel.map(|ut| ut.cost <= g.player_prestige).unwrap_or(false) && point.is_some();
    action_bar(
        frame,
        app,
        parts[3],
        &[("Enter", label.as_str(), if ok { pal::BLUE } else { pal::RULE }), ("Esc", "Zamknij", pal::FADED)],
    );
    raise_sheet(frame.buffer_mut(), area, pal::BLUE);
}

/// Upgrading a unit during a battle: options, a side-by-side comparison and the priced action.
pub(super) fn draw_upgrade_modal(frame: &mut Frame, app: &App) {
    let (Some(g), Some(uid)) = (&app.game, app.upgrade_unit_id) else {
        return;
    };
    let Some(unit) = g.unit_by_id(uid) else {
        return;
    };
    begin_sheet(app);
    let cur_ut = g.unit_type(&unit.type_id);
    let opts = g.upgrade_options(uid);
    let theme = g.active_theme();

    let comp_lines = if let Some((tid, _)) = opts.get(app.upgrade_index) {
        build_upgrade_comparison_lines(cur_ut, g.unit_type(tid), theme)
    } else {
        vec![Line::from(Span::styled("Ten oddział nie ma dalszych ścieżek ulepszeń.", st(pal::FADED)))]
    };
    let list_h = (opts.len() as u16).clamp(1, 8);
    // Border + padding (4), header (2), list, gap (1), comparison (+2 for wrapped description), action bar (4).
    let want_h = 4 + 2 + list_h + 1 + comp_lines.len() as u16 + 2 + 4;
    let screen = frame.area();
    let area = centered_fixed(84, want_h.min(screen.height.saturating_sub(2)), screen);
    frame.render_widget(Clear, area);
    let block = modal_block(&format!("Ulepszenie: {}", unit.name));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Length(list_h), Constraint::Length(1), Constraint::Min(4), Constraint::Length(4)])
        .split(inner);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Prestiż ", st(pal::FADED)),
            Span::styled(g.player_prestige.to_string(), bold(pal::BRASS)),
            Span::styled(format!("     Obecnie {} {}", cur_ut.class.icon_for(theme), cur_ut.name), st(pal::FADED)),
        ])),
        parts[0],
    );
    let w = parts[1].width as usize;
    let visible = parts[1].height as usize;
    let start = if app.upgrade_index >= visible { app.upgrade_index + 1 - visible } else { 0 };
    app.pick_list.set(Some(ListHit { rows: parts[1], first: start, per: 1 }));
    let lines: Vec<Line> = opts
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(i, (tid, cost))| {
            let ut = g.unit_type(tid);
            pick_row(i == app.upgrade_index, ut.class.icon_for(theme), &ut.name, vec![], *cost, g.player_prestige, w)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), parts[1]);
    frame.render_widget(
        Paragraph::new(comp_lines)
            .wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::TOP).border_style(st(pal::RULE))),
        parts[3],
    );

    let sel = opts.get(app.upgrade_index);
    let label = match sel {
        None => "Nic do wyboru".to_string(),
        Some((tid, cost)) if *cost <= g.player_prestige => format!("Ulepsz: {} za {}", g.unit_type(tid).name, cost),
        Some((_, cost)) => format!("Brakuje {} prestiżu", cost - g.player_prestige),
    };
    let ok = sel.map(|(_, c)| *c <= g.player_prestige).unwrap_or(false);
    action_bar(
        frame,
        app,
        parts[4],
        &[("Enter", label.as_str(), if ok { pal::BLUE } else { pal::RULE }), ("Esc", "Zamknij", pal::FADED)],
    );
    raise_sheet(frame.buffer_mut(), area, pal::BLUE);
}

pub(super) fn draw_confirm_modal(frame: &mut Frame, app: &App, action_kind: ConfirmAction) {
    let disband = disband_text(app);
    let (title, question, consequence, yes): (&str, String, String, &str) = match action_kind {
        ConfirmAction::QuitApp => (
            "Wyjście z gry",
            "Zamknąć BlitzTerm?".into(),
            "Niezapisane postępy przepadną (F5 zapisuje grę w bitwie i w Sztabie).".into(),
            "Wyjdź z gry",
        ),
        ConfirmAction::LeaveScenario => (
            "Powrót do menu",
            "Wrócić do Menu Głównego?".into(),
            "Niezapisane postępy przepadną (F5 zapisuje grę).".into(),
            "Wróć do menu",
        ),
        ConfirmAction::DisbandUnit => ("Rozwiązanie oddziału", disband.0, disband.1, "Rozwiąż oddział"),
        ConfirmAction::LoadGame => (
            "Wczytanie zapisu",
            "Wczytać zapisaną grę?".into(),
            format!(
                "Bieżąca rozgrywka zostanie zastąpiona zapisem: {}. Niezapisane postępy przepadną.",
                app.save_summary.as_deref().unwrap_or("ostatni zapis")
            ),
            "Wczytaj zapis",
        ),
    };
    let area = centered_fixed(64, 13, frame.area());
    begin_sheet(app);
    frame.render_widget(Clear, area);
    let block = modal_block(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(4)])
        .split(inner);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(question, bold(pal::PAPER))),
            Line::from(""),
            Line::from(Span::styled(consequence, st(pal::FADED))),
        ])
        .wrap(Wrap { trim: true }),
        parts[0],
    );
    let stay = if action_kind == ConfirmAction::DisbandUnit { "Zatrzymaj oddział" } else { "Zostań" };
    action_bar(frame, app, parts[1], &[("Enter", yes, pal::RED), ("Esc", stay, pal::BLUE)]);
    raise_sheet(frame.buffer_mut(), area, pal::RED);
}

/// Question and consequence for disbanding the HQ's selected unit.
fn disband_text(app: &App) -> (String, String) {
    let (Some(prog), Some(camp)) = (&app.progress, app.current_campaign()) else {
        return (String::new(), String::new());
    };
    let Some(cu) = prog.core_army.get(app.hq_unit_idx) else {
        return (String::new(), String::new());
    };
    let refund = camp.unit_types.get(&cu.type_id).map(|u| (u.cost * 3) / 10).unwrap_or(30);
    (
        format!("Rozwiązać oddział {}?", cu.name),
        format!(
            "Oddział zniknie z armii rdzeniowej na stałe, razem z doświadczeniem ({}★) i odznaczeniami. Wróci {} prestiżu.",
            cu.stars(),
            refund
        ),
    )
}
