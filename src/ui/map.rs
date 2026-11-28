use super::*;
use super::inspector::star_tier_color;

/// Renders a seamless 10x5 odd-q hex map with subtle RGB terrain texture, auto-tiled rivers/roads,
/// full-color tabletop unit counters, and crisp highlight overlays.
pub(super) fn render_hex_map(buf: &mut Buffer, area: Rect, app: &App, game: &GameState) {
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
                let textured = hex_texture_rgb(terrain_bg_rgb(terrain, game.active_theme()), hex);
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
        let icon = eff_ut.class.icon_for(game.active_theme());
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
            &format!("{:>2}", unit.strength),
            Style::default()
                .fg(str_color)
                .bg(counter_bot_bg)
                .add_modifier(Modifier::BOLD),
        );

        if unit.side == Side::Player {
            let (can_move, can_attack) = game.unit_action_flags(unit);
            if can_move {
                let mcol = if ut.has_recon_move() {
                    Color::Rgb(245, 95, 255)
                } else {
                    Color::LightGreen
                };
                put_str(
                    buf,
                    area,
                    x + 4,
                    y + 3,
                    "●",
                    Style::default()
                        .fg(mcol)
                        .bg(counter_bot_bg)
                        .add_modifier(Modifier::BOLD),
                );
            } else {
                put_str(buf, area, x + 4, y + 3, " ", Style::default().bg(counter_bot_bg));
            }
            if can_attack {
                put_str(
                    buf,
                    area,
                    x + 5,
                    y + 3,
                    "●",
                    Style::default()
                        .fg(Color::LightRed)
                        .bg(counter_bot_bg)
                        .add_modifier(Modifier::BOLD),
                );
            } else {
                put_str(buf, area, x + 5, y + 3, " ", Style::default().bg(counter_bot_bg));
            }
        } else {
            put_str(buf, area, x + 4, y + 3, "  ", Style::default().bg(counter_bot_bg));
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
        let theme = game.active_theme();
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

pub(super) fn render_minimap(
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

