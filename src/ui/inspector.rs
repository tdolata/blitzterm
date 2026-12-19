use super::*;
use super::map::{render_hex_map, render_minimap};
use super::menu::{
    bold, cols, fit, hints_bar, key_hints, pal, panel, raise_sheet, register_hints, sheet_rect, star_spans, st, strength_pips,
};

/// Battle screen, built on the Main Menu / briefing pattern: a ledger heading on the map table,
/// raised sheets (minimap, field report, operational map) and a key-hint line with room below it.
pub(super) fn draw_playing(frame: &mut Frame, app: &mut App, gfx: &mut GfxRenderer) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Style::default().bg(pal::TABLE)), area);
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Min(10), Constraint::Length(2)])
        .split(area);

    if let Some(g) = &app.game {
        frame.render_widget(
            Paragraph::new(battle_ledger(app, g, root[0].width))
                .block(Block::default().borders(Borders::BOTTOM).border_style(st(pal::RULE))),
            root[0],
        );
    }

    let body = Rect { x: root[1].x + 1, y: root[1].y + 1, width: root[1].width.saturating_sub(2), height: root[1].height.saturating_sub(1) };
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(42), Constraint::Min(44)])
        .spacing(1)
        .split(body);

    // Operational map sheet.
    let map_sheet = sheet_rect(cols[1]);
    let mode = if app.pixel_mode {
        format!("grafika {} {}%", app.gfx_protocol_label, (app.gfx_zoom() * 100.0).round() as i32)
    } else {
        "tekst".to_string()
    };
    let map_block = panel(&format!("Mapa operacyjna  ({}, g zmienia)", mode), false);
    let map_inner = map_block.inner(map_sheet);
    app.map_rect = map_inner;
    frame.render_widget(map_block, map_sheet);
    raise_sheet(frame.buffer_mut(), map_sheet, pal::RULE);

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
        new_minimap_rect = draw_inspector(frame, cols[0], app, g, vis_cols, vis_rows);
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

    // Key hints (or the latest status message), with an empty row below them.
    let hints: Vec<(&str, &str)> = if app.is_ai_animating() {
        vec![("Spacja", "pomiń animację tury przeciwnika")]
    } else if app.game.as_ref().map(|g| g.deployment_phase).unwrap_or(false) {
        vec![("klik", "wybierz i przestaw oddział"), ("t", "rozpocznij bitwę"), ("Ctrl+Q", "menu"), ("?", "pomoc")]
    } else {
        // Most important first: when the row is too narrow, hints drop from the end, but "?" stays.
        vec![
            ("Enter", "akcja"),
            ("t", "koniec tury"),
            ("n", "następny"),
            ("z", "cofnij"),
            ("r/e", "uzupełnij"),
            ("u", "ulepsz"),
            ("p", "werbuj"),
            ("s", "zaopatrz"),
            ("F5", "zapisz"),
            ("?", "pomoc"),
        ]
    };
    hints_bar(frame, app, root[2], &hints);
}

/// Heading ledger: battle, turn, objectives, readiness, prestige, weather and map state —
/// or, during the enemy's turn / deployment, what is happening right now.
fn battle_ledger(app: &App, g: &GameState, width: u16) -> Line<'static> {
    // Roomy first; on narrower terminals tighter gaps and no battle number, then a shorter name.
    for (gap, full) in [(5, true), (3, false), (2, false)] {
        let line = battle_ledger_with(app, g, gap, full, gap > 2, usize::MAX);
        if line.width() <= width as usize {
            return line;
        }
    }
    let widest = battle_ledger_with(app, g, 2, false, false, usize::MAX);
    let excess = widest.width().saturating_sub(width as usize);
    let name_w = cols(&g.scenario.name).saturating_sub(excess).max(8);
    battle_ledger_with(app, g, 2, false, false, name_w)
}

/// One form of the heading: `gap` spaces between fields, the battle's number in the campaign
/// (`with_index`), the core counter (`with_core`, also shown per unit in the field report).
fn battle_ledger_with(app: &App, g: &GameState, gap: usize, with_index: bool, with_core: bool, name_w: usize) -> Line<'static> {
    let label = |s: &str| Span::styled(format!("{}{} ", " ".repeat(gap), s), st(pal::FADED));
    if let Some(banner) = &app.ai_banner {
        return Line::from(vec![
            Span::styled(format!(" Tura przeciwnika ({}) ", app.ai_kind.label()), bold(pal::RED)),
            Span::styled(format!("  {}", banner), st(pal::PAPER)),
        ]);
    }
    let name = if name_w == usize::MAX { g.scenario.name.clone() } else { fit(&g.scenario.name, name_w) };
    let mut spans = vec![Span::styled(format!(" {}", name), bold(pal::PAPER))];
    if with_index {
        spans.push(Span::styled(format!("  {} z {}", g.scenario_index + 1, g.campaign.scenarios.len()), st(pal::FADED)));
    }
    if g.deployment_phase {
        spans.push(Span::styled("     Faza rozstawienia", bold(pal::BLUE)));
        spans.push(Span::styled(
            ": przestaw oddziały w obrębie niebieskich pól, potem t rozpoczyna bitwę",
            st(pal::FADED),
        ));
        return Line::from(spans);
    }
    let (owned, total) = g.victory_hex_counts();
    let (ready, units) = g.player_action_counts();
    let theme = g.active_theme();
    spans.extend([
        label("Tura"),
        Span::styled(format!("{} z {}", g.turn, g.max_turns), bold(pal::PAPER)),
        label("Cele"),
        Span::styled(format!("{}/{}", owned, total), bold(pal::BRASS)),
        label("Gotowe"),
        Span::styled(format!("{}/{}", ready, units), bold(if ready > 0 { pal::BLUE } else { pal::FADED })),
    ]);
    if with_core {
        spans.push(label("Rdzeń"));
        spans.push(Span::styled(format!("{}/{}", g.player_core_count(), MAX_CORE_UNITS), bold(pal::PAPER)));
    }
    spans.extend([
        label("Prestiż"),
        Span::styled(g.player_prestige.to_string(), bold(pal::BRASS)),
        Span::styled(format!(" +{}", g.prestige_per_turn), st(pal::FADED)),
        label("Pogoda"),
        Span::styled(format!("{}{}", g.weather.icon_for(theme), g.weather.label_for(theme)), st(pal::PAPER)),
    ]);
    if g.next_weather != g.weather {
        spans.push(Span::styled(format!(" potem {}", g.next_weather.label_for(theme).to_lowercase()), st(pal::FADED)));
    }
    if !g.fow_enabled {
        spans.push(Span::styled(format!("{}mgła wojny wyłączona", " ".repeat(gap)), st(pal::FADED)));
    }
    if g.has_air_units() {
        spans.push(label("Warstwa"));
        spans.push(Span::styled(
            if app.air_layer { "powietrze" } else { "ziemia" },
            bold(if app.air_layer { pal::BLUE } else { pal::PAPER }),
        ));
    }
    Line::from(spans)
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

/// Section title inside the field report sheet.
fn section(title: &str) -> Line<'static> {
    Line::from(Span::styled(title.to_string(), bold(pal::PAPER)))
}

fn rule(w: u16) -> Line<'static> {
    Line::from(Span::styled("─".repeat(w as usize), st(pal::RULE)))
}

/// Left column: the minimap sheet and the "field report" sheet (terrain, unit, combat forecast, log).
fn draw_inspector(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    game: &GameState,
    vis_cols: i32,
    vis_rows: i32,
) -> Rect {
    let minimap_rows = ((game.height.div_ceil(2) as u16) + 2).clamp(6, 11);
    let split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(minimap_rows + 1), Constraint::Min(10)])
        .split(area);

    // Minimap sheet (click / drag to jump the camera).
    let mm_sheet = sheet_rect(split[0]);
    let mm_block = panel("Minimapa", false);
    let mm_inner = mm_block.inner(mm_sheet);
    frame.render_widget(mm_block, mm_sheet);
    raise_sheet(frame.buffer_mut(), mm_sheet, pal::RULE);
    render_minimap(frame.buffer_mut(), mm_inner, app, game, vis_cols, vis_rows);

    // Field report sheet.
    let rep_sheet = sheet_rect(split[1]);
    let rep_block = panel("Meldunek polowy", false);
    let inner = rep_block.inner(rep_sheet);
    frame.render_widget(rep_block, rep_sheet);
    let attack_hover = app.attackable_hexes.contains(&app.cursor);
    raise_sheet(frame.buffer_mut(), rep_sheet, if attack_hover { pal::RED } else { pal::BLUE });
    let inner = Rect { x: inner.x + 1, width: inner.width.saturating_sub(2), ..inner };
    let w = inner.width;

    let terrain = terrain_lines(app, game);
    let (unit, actions) = unit_lines(app, game, w);
    for (row, hints) in actions.unwrap_or_default() {
        let y = inner.y + (terrain.len() + 1 + row) as u16;
        if y < inner.bottom() {
            let pairs: Vec<(&str, &str)> = hints.iter().map(|(k, d)| (k.as_str(), d.as_str())).collect();
            register_hints(app, inner.x, y, 0, &pairs);
        }
    }
    let forecast = forecast_lines(app, game);

    let mut lines: Vec<Line> = Vec::new();
    lines.extend(terrain);
    lines.push(rule(w));
    lines.extend(unit);
    lines.push(rule(w));
    lines.extend(forecast);
    lines.push(rule(w));
    lines.push(section("Dziennik"));
    let used = lines.len() as u16;
    let log_rows = inner.height.saturating_sub(used) as usize;
    let start = game.log.len().saturating_sub(log_rows.max(1));
    let n = game.log.len();
    for (i, entry) in game.log[start..].iter().enumerate() {
        let latest = start + i + 1 == n;
        lines.push(Line::from(Span::styled(
            fit(entry, w as usize).trim_end().to_string(),
            if latest { st(pal::PAPER) } else { st(pal::FADED) },
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
    mm_inner
}

fn terrain_lines(app: &App, game: &GameState) -> Vec<Line<'static>> {
    let h = app.cursor;
    let mut out = vec![Line::from(vec![
        Span::styled("Teren", bold(pal::PAPER)),
        Span::styled(format!("  pole {}, {}", h.col, h.row), st(pal::FADED)),
    ])];
    if !game.is_explored_by_player(h) {
        out.push(Line::from(Span::styled("Niezbadany (mgła wojny).", st(pal::FADED))));
        return out;
    }
    let t = game.terrain_at(h);
    let theme = game.active_theme();
    out.push(Line::from(vec![
        Span::raw(t.inspector_icon_for(theme)),
        Span::styled(t.name_for(theme), bold(pal::PAPER)),
        Span::styled(format!("  obrona {:+}, okopanie do {}", t.defense_bonus(), t.max_entrenchment()), st(pal::FADED)),
    ]));
    let cost = |c: UnitClass| t.move_cost(c).map(|v| v.to_string()).unwrap_or_else(|| "×".to_string());
    let mut mv = vec![
        Span::styled("Ruch  ", st(pal::FADED)),
        Span::styled(
            format!(
                "{} {}  {} {}  {} {}  {} {}",
                UnitClass::Infantry.icon_for(theme),
                cost(UnitClass::Infantry),
                UnitClass::Skirmisher.icon_for(theme),
                cost(UnitClass::Skirmisher),
                UnitClass::Cavalry.icon_for(theme),
                cost(UnitClass::Cavalry),
                UnitClass::Artillery.icon_for(theme),
                cost(UnitClass::Artillery),
            ),
            st(pal::PAPER),
        ),
    ];
    if t == TerrainType::River {
        mv.push(Span::styled("  zatrzymuje", st(pal::RED)));
    }
    if let Some(c) = app.reachable.get(&h) {
        mv.push(Span::styled(format!("  koszt tu {}", c), st(pal::BLUE)));
    }
    out.push(Line::from(mv));
    if let Some(obj) = game.objectives.get(&h) {
        let owner = match obj.owner {
            Some(Side::Player) => game.campaign.meta.player_faction.short.clone(),
            Some(Side::Enemy) => game.campaign.meta.enemy_faction.short.clone(),
            None => "neutralny".to_string(),
        };
        let mut sp = vec![];
        if obj.is_victory_hex {
            sp.push(Span::styled("★ ", st(pal::BRASS)));
        }
        sp.push(Span::styled(obj.name.clone(), st(pal::PAPER)));
        sp.push(Span::styled(format!("  {}", owner), st(pal::FADED)));
        if obj.is_deploy_hex {
            sp.push(Span::styled(", punkt mobilizacji", st(pal::FADED)));
        }
        out.push(Line::from(sp));
    }
    out
}

/// Unit section of the field report, plus the row and hints of the unit's order keys (clickable).
#[allow(clippy::type_complexity)]
fn unit_lines(app: &App, game: &GameState, w: u16) -> (Vec<Line<'static>>, Option<Vec<(usize, Vec<(String, String)>)>>) {
    let h = app.cursor;
    let visible = game.is_visible_to_player(h);
    let inspected = game
        .unit_at_layer(h, app.air_layer)
        .filter(|u| u.side == Side::Player || visible)
        .or_else(|| app.selected_unit_id.and_then(|id| game.unit_by_id(id)));
    let mut out = vec![section("Jednostka")];
    let Some(u) = inspected else {
        out.push(Line::from(Span::styled("Brak oddziału na tym polu.", st(pal::FADED))));
        out.push(Line::from(vec![
            Span::styled("Kliknij oddział lub naciśnij ", st(pal::FADED)),
            Span::styled("n", bold(pal::PAPER)),
            Span::styled(".", st(pal::FADED)),
        ]));
        return (out, None);
    };
    let theme = game.active_theme();
    let ut = game.unit_type(&u.type_id);
    let own = u.side == Side::Player;
    let side_col = if own { pal::BLUE } else { pal::RED };

    let (n1, n2) = wrap_unit_name_two_lines(&u.name, (w as usize).saturating_sub(2).max(12), (w as usize).saturating_sub(2).max(12));
    out.push(Line::from(vec![
        Span::styled(format!("{} ", ut.class.icon_for(theme)), bold(side_col)),
        Span::styled(n1, bold(pal::PAPER)),
    ]));
    if let Some(n2) = n2 {
        out.push(Line::from(Span::styled(format!("  {}", n2), st(pal::PAPER))));
    }

    // Type line: class, armour, role tags — sentence case, comma separated.
    let mut tags: Vec<String> = vec![
        ut.class.label_for(theme).to_lowercase(),
        if ut.is_hard_target { "ciężka".into() } else { "lekka".into() },
    ];
    if ut.has_recon_move() {
        tags.push("zwiad".into());
    }
    if ut.is_engineer {
        tags.push("saperzy".into());
    }
    if ut.is_carrier {
        tags.push("lotniskowiec".into());
    } else if ut.carrier_capable {
        tags.push("pokładowy".into());
    }
    if own {
        tags.push(if u.is_core { "rdzeń".into() } else { "pomocniczy".into() });
    }
    let mut type_spans = vec![Span::styled(fit(&tags.join(", "), w as usize).trim_end().to_string(), st(pal::FADED))];
    if ut.aura_bonus > 0 {
        type_spans.push(Span::styled(format!("  ✦ aura +{}", ut.aura_bonus), st(pal::BLUE)));
    } else if game.aura_bonus_for(u.id) > 0 {
        type_spans.push(Span::styled(format!("  ✦ +{} z aury", game.aura_bonus_for(u.id)), st(pal::BLUE)));
    }
    out.push(Line::from(type_spans));

    let label = |s: &str| Span::styled(format!("{:<9}", s), st(pal::FADED));
    let mut s_line = vec![label("Siła")];
    s_line.extend(strength_pips(u.strength, true));
    s_line.push(Span::raw(" "));
    s_line.extend(star_spans(u.stars()));
    out.push(Line::from(s_line));

    let mut supply_spans = vec![
        label("Amunicja"),
        Span::styled(format!("{}/{}", u.ammo, ut.ammo), bold(if u.ammo == 0 { pal::RED } else { pal::PAPER })),
    ];
    let max_fuel = game.unit_max_fuel(u);
    if max_fuel > 0 {
        let low = if ut.is_air() { ut.movement + 2 } else { 3 };
        supply_spans.push(Span::styled("   paliwo ", st(pal::FADED)));
        supply_spans.push(Span::styled(format!("{}/{}", u.fuel, max_fuel), bold(if u.fuel <= low { pal::RED } else { pal::PAPER })));
    }
    let supply = game.supply_level(u.id);
    if supply < 100 {
        supply_spans.push(Span::styled(
            if supply == 0 { "   okrążony" } else { "   zaopatrzenie 50%" },
            bold(pal::RED),
        ));
    }
    out.push(Line::from(supply_spans));

    // Combat and manoeuvre stats (hero bonuses included).
    let (ha, hd, hi) = (u.hero_attack_bonus(), u.hero_defense_bonus(), u.hero_initiative_bonus());
    let atk = if ut.air_attack > 0 {
        format!("{}/{}/{}", ut.soft_attack + ha, ut.hard_attack + ha, ut.air_attack + ha)
    } else {
        format!("{}/{}", ut.soft_attack + ha, ut.hard_attack + ha)
    };
    let def = if ut.air_defense.is_some() || ut.is_air() || ut.air_attack > 0 {
        format!("{}/{}/{}", ut.defense + hd, ut.close_defense + hd, ut.effective_air_defense() + hd)
    } else {
        format!("{}/{}", ut.defense + hd, ut.close_defense + hd)
    };
    let v = |s: String| Span::styled(s, st(pal::PAPER));
    out.push(Line::from(vec![
        Span::styled("⚔  ", st(pal::FADED)),
        v(format!("{:<9}", atk)),
        Span::styled("🛡  ", st(pal::FADED)),
        v(format!("{:<9}", def)),
        Span::styled("⚡ ", st(pal::FADED)),
        v((ut.initiative + hi).to_string()),
    ]));
    let eff_mov = if ut.movement > 0 { ut.movement + u.hero_movement_bonus() } else { 0 };
    let mov = if ut.has_recon_move() && !u.has_moved && u.movement_left > 0 && u.movement_left < eff_mov {
        format!("{}/{}", u.movement_left, eff_mov)
    } else {
        eff_mov.to_string()
    };
    out.push(Line::from(vec![
        Span::styled("🥾 ", st(pal::FADED)),
        v(format!("{:<4}", mov)),
        Span::styled("🎯 ", st(pal::FADED)),
        v(format!("{:<4}", ut.range + u.hero_range_bonus())),
        Span::styled("👀 ", st(pal::FADED)),
        v(format!("{:<4}", ut.spotting + u.hero_spotting_bonus())),
        Span::styled("🧱 ", st(pal::FADED)),
        v(u.entrenchment.to_string()),
    ]));
    if !u.heroes.is_empty() {
        let badges: Vec<&str> = u.heroes.iter().map(|h| h.short_badge()).collect();
        out.push(Line::from(vec![Span::styled("🏅 ", st(pal::BRASS)), Span::styled(badges.join("  "), st(pal::BRASS))]));
    }
    if game.unit_at_sea(u) {
        out.push(Line::from(vec![
            Span::styled("⚓ ", bold(pal::BLUE)),
            Span::styled("na morzu: płynie lub ląduje, nie atakuje", st(pal::FADED)),
        ]));
    }
    if let Some(tr) = game.unit_transport_type(u) {
        out.push(Line::from(vec![
            Span::styled(format!("▤ {}", tr.short), if u.embarked { bold(pal::PAPER) } else { st(pal::FADED) }),
            Span::styled(
                if u.embarked { "  w transporcie" } else { "  transport gotowy" },
                st(pal::FADED),
            ),
            Span::styled(format!("  ruch {}", tr.movement), st(pal::FADED)),
        ]));
    }

    let mut actions: Option<Vec<(usize, Vec<(String, String)>)>> = None;
    // Order keys act on the selected unit (or, with none selected, the one under the cursor), so
    // they are offered only when that is the unit shown here.
    let acted_on = app.selected_unit_id.or(own.then_some(u.id));
    if own {
        let (can_move, can_attack) = game.unit_action_flags(u);
        out.push(Line::from(vec![
            Span::styled(if can_move { "● " } else { "○ " }, st(if can_move { pal::BLUE } else { pal::RULE })),
            Span::styled("ruch", st(if can_move { pal::PAPER } else { pal::FADED })),
            Span::styled(if can_attack { "    ● " } else { "    ○ " }, st(if can_attack { pal::RED } else { pal::RULE })),
            Span::styled("atak", st(if can_attack { pal::PAPER } else { pal::FADED })),
        ]));
        let mut hints: Vec<(String, String)> = Vec::new();
        if let Some(rc) = game.reinforce_cost(u.id, false) {
            let ec = game.reinforce_cost(u.id, true).unwrap_or(rc);
            hints.push(("r".into(), format!("uzupełnij {}", rc)));
            hints.push(("e".into(), format!("elitarnie {}", ec)));
        }
        if u.transport_id.is_some() {
            hints.push(("m".into(), if u.embarked { "wysiądź".into() } else { "wsiądź".into() }));
        }
        if !game.upgrade_options(u.id).is_empty() {
            hints.push(("u".into(), "ulepsz".into()));
        }
        if !hints.is_empty() && acted_on == Some(u.id) {
            // As many rows as the narrow column needs; each row's hints are clickable.
            let mut rows: Vec<Vec<(String, String)>> = vec![vec![]];
            for h in hints {
                let mut trial = rows.last().cloned().unwrap_or_default();
                trial.push(h.clone());
                let pairs: Vec<(&str, &str)> = trial.iter().map(|(k, d)| (k.as_str(), d.as_str())).collect();
                if key_hints(&pairs).width() > w as usize + 1 && !rows.last().map(|r| r.is_empty()).unwrap_or(true) {
                    rows.push(vec![h]);
                } else if let Some(last) = rows.last_mut() {
                    last.push(h);
                }
            }
            let mut placed = Vec::new();
            for row in rows {
                let pairs: Vec<(&str, &str)> = row.iter().map(|(k, d)| (k.as_str(), d.as_str())).collect();
                let mut line = key_hints(&pairs);
                line.spans.remove(0);
                placed.push((out.len(), row));
                out.push(line);
            }
            actions = Some(placed);
        }
    }
    (out, actions)
}

fn forecast_lines(app: &App, game: &GameState) -> Vec<Line<'static>> {
    let h = app.cursor;
    let mut out = vec![section("Prognoza walki")];
    let preview = app.selected_unit_id.filter(|_| app.attackable_hexes.contains(&h)).and_then(|sel| {
        game.unit_at_exact_layer(h, app.air_layer)
            .filter(|u| u.side == Side::Enemy)
            .and_then(|d| game.preview_combat(sel, d.id))
            .or_else(|| {
                game.unit_at_exact_layer(h, !app.air_layer)
                    .filter(|u| u.side == Side::Enemy)
                    .and_then(|d| game.preview_combat(sel, d.id))
            })
    });
    let Some(p) = preview else {
        out.push(Line::from(Span::styled("Wybierz oddział i wskaż wroga na", st(pal::FADED))));
        out.push(Line::from(Span::styled("czerwonym polu, aby zobaczyć wynik.", st(pal::FADED))));
        return out;
    };
    out.push(Line::from(vec![
        Span::styled("Twoje straty ", st(pal::FADED)),
        Span::styled(format!("−{}", p.expected_attacker_loss), bold(pal::RED)),
        Span::styled("     wroga ", st(pal::FADED)),
        Span::styled(format!("−{}", p.expected_defender_loss), bold(pal::BLUE)),
    ]));
    let mut mods = format!("Teren {:+}, okopanie {}", p.terrain_bonus, p.entrenchment);
    if p.attacker_aura > 0 || p.defender_aura > 0 {
        mods.push_str(&format!(", aura +{}/+{}", p.attacker_aura, p.defender_aura));
    }
    out.push(Line::from(Span::styled(mods, st(pal::FADED))));
    let art_visible = p
        .support_artillery_id
        .and_then(|aid| game.unit_by_id(aid))
        .map(|a| game.is_visible_to_player(a.pos))
        .unwrap_or(false);
    let (note, col) = if art_visible {
        (format!("Wsparcie artylerii obrońcy: −{} dla ciebie.", p.expected_support_loss), pal::RED)
    } else if p.engineer_assault {
        ("Saperzy ignorują okopanie i twardą obronę.".to_string(), pal::BLUE)
    } else if p.rugged_defense_chance > 0 {
        (format!("Ryzyko twardej obrony {}%.", p.rugged_defense_chance), pal::RED)
    } else if p.can_overrun {
        ("Możliwe przełamanie i drugi atak.".to_string(), pal::BRASS)
    } else if p.defender_trapped {
        ("Wróg bez drogi odwrotu: rozbity skapituluje.".to_string(), pal::BRASS)
    } else if p.retaliates {
        ("Wróg odpowie ogniem.".to_string(), pal::FADED)
    } else {
        ("Ostrzał bez kontrataku.".to_string(), pal::FADED)
    };
    out.push(Line::from(Span::styled(note, st(col))));
    out
}
