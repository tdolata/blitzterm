use crate::app::App;
use crate::data::{TerrainType, UnitClass};
use crate::game::{GameState, Side};
use crate::hex::Hex;
use image::{DynamicImage, Rgba, RgbaImage};
use ratatui::layout::Rect;
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::StatefulProtocol;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// Base flat-top odd-q hex pixel dimensions (at zoom = 1.0).
pub const BASE_HEX_R: f32 = 26.0;
pub const BASE_HEX_DX: f32 = 39.0;
pub const BASE_HEX_DY: f32 = 45.0;
pub const MARGIN_X: i32 = 32;
pub const MARGIN_Y: i32 = 30;

pub const ZOOM_LEVELS: [f32; 5] = [0.85, 1.0, 1.3, 1.6, 2.0];
pub const DEFAULT_ZOOM_IDX: usize = 2; // 1.3x by default for crisp, readable symbols

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GraphicsArg {
    Auto,
    ForcePixel(Option<ProtocolType>),
    ForceText,
}

pub struct GfxRenderer {
    pub picker: Picker,
    pub pixel_mode: bool,
    pub protocol_label: &'static str,
    pub cached_protocol: Option<StatefulProtocol>,
    last_hash: u64,
    last_area: Rect,
    // Menu graphics cache
    pub menu_banner_proto: Option<StatefulProtocol>,
    last_banner_area: Rect,
    pub camp_preview_proto: Option<StatefulProtocol>,
    last_preview_area: Rect,
    last_preview_camp_id: String,
}

impl GfxRenderer {
    pub fn init(arg: GraphicsArg) -> Self {
        let mut picker =
            Picker::from_query_stdio().unwrap_or_else(|_| Picker::from_fontsize((8, 16)));
        let detected = picker.protocol_type();

        let (pixel_mode, final_proto) = match arg {
            GraphicsArg::ForceText => (false, detected),
            GraphicsArg::ForcePixel(Some(p)) => {
                picker.set_protocol_type(p);
                (true, p)
            }
            GraphicsArg::ForcePixel(None) => (true, detected),
            GraphicsArg::Auto => {
                let has_native_gfx = matches!(
                    detected,
                    ProtocolType::Sixel | ProtocolType::Kitty | ProtocolType::Iterm2
                );
                (has_native_gfx, detected)
            }
        };

        let protocol_label = match final_proto {
            ProtocolType::Sixel => "Sixel",
            ProtocolType::Kitty => "Kitty",
            ProtocolType::Iterm2 => "iTerm2",
            ProtocolType::Halfblocks => "Halfblocks",
        };

        Self {
            picker,
            pixel_mode,
            protocol_label,
            cached_protocol: None,
            last_hash: 0,
            last_area: Rect::default(),
            menu_banner_proto: None,
            last_banner_area: Rect::default(),
            camp_preview_proto: None,
            last_preview_area: Rect::default(),
            last_preview_camp_id: String::new(),
        }
    }

    pub fn font_size(&self) -> (u16, u16) {
        let (w, h) = self.picker.font_size();
        (w.max(6), h.max(12))
    }

    pub fn visible_hex_grid(&self, area: Rect, zoom: f32) -> (i32, i32) {
        let (fw, fh) = self.font_size();
        let px_w = (area.width as i32) * (fw as i32);
        let px_h = (area.height as i32) * (fh as i32);
        let dx = (BASE_HEX_DX * zoom).round() as i32;
        let dy = (BASE_HEX_DY * zoom).round() as i32;
        let cols = ((px_w - MARGIN_X) / dx.max(1)).max(1);
        let rows = ((px_h - MARGIN_Y) / dy.max(1)).max(1);
        (cols, rows)
    }

    pub fn invalidate(&mut self) {
        self.last_hash = 0;
        self.cached_protocol = None;
    }

    pub fn ensure_frame(&mut self, area: Rect, app: &App, game: &GameState) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let hash = compute_render_hash(area, app, game);
        if self.cached_protocol.is_some() && self.last_hash == hash && self.last_area == area {
            return;
        }
        let (fw, fh) = self.font_size();
        let img_w = ((area.width as u32) * (fw as u32)).clamp(64, 2400);
        let img_h = ((area.height as u32) * (fh as u32)).clamp(64, 1600);

        let img = render_pixel_map(img_w, img_h, app, game);
        let proto = self
            .picker
            .new_resize_protocol(DynamicImage::ImageRgba8(img));
        self.cached_protocol = Some(proto);
        self.last_hash = hash;
        self.last_area = area;
    }

    pub fn ensure_menu_banner(&mut self, area: Rect) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        if self.menu_banner_proto.is_some() && self.last_banner_area == area {
            return;
        }
        let (fw, fh) = self.font_size();
        let img_w = ((area.width as u32) * (fw as u32)).clamp(120, 1800);
        let img_h = ((area.height as u32) * (fh as u32)).clamp(48, 360);
        let img = render_title_banner(img_w, img_h);
        self.menu_banner_proto = Some(
            self.picker
                .new_resize_protocol(DynamicImage::ImageRgba8(img)),
        );
        self.last_banner_area = area;
    }

    pub fn ensure_campaign_preview(&mut self, area: Rect, campaign_id: &str, campaign_era: &str) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        if self.camp_preview_proto.is_some()
            && self.last_preview_area == area
            && self.last_preview_camp_id == campaign_id
        {
            return;
        }
        let (fw, fh) = self.font_size();
        let img_w = ((area.width as u32) * (fw as u32)).clamp(100, 1200);
        let img_h = ((area.height as u32) * (fh as u32)).clamp(48, 320);
        let img = render_campaign_card(img_w, img_h, campaign_id, campaign_era);
        self.camp_preview_proto = Some(
            self.picker
                .new_resize_protocol(DynamicImage::ImageRgba8(img)),
        );
        self.last_preview_area = area;
        self.last_preview_camp_id = campaign_id.to_string();
    }
}

pub fn pixel_screen_to_hex(
    mx: u16,
    my: u16,
    map_rect: Rect,
    font_size: (u16, u16),
    camera_col: i32,
    camera_row: i32,
    zoom: f32,
    game: &GameState,
) -> Option<Hex> {
    if mx < map_rect.x
        || mx >= map_rect.x + map_rect.width
        || my < map_rect.y
        || my >= map_rect.y + map_rect.height
    {
        return None;
    }
    let (fw, fh) = (font_size.0.max(6) as f32, font_size.1.max(12) as f32);
    let px = (mx - map_rect.x) as f32 * fw + fw * 0.5;
    let py = (my - map_rect.y) as f32 * fh + fh * 0.5;

    let r_px = BASE_HEX_R * zoom;
    let dx_px = BASE_HEX_DX * zoom;
    let dy_px = BASE_HEX_DY * zoom;

    let approx_c = ((px - MARGIN_X as f32) / dx_px).round() as i32 + camera_col;
    let approx_r = ((py - MARGIN_Y as f32) / dy_px).round() as i32 + camera_row;

    let mut best: Option<(Hex, f32)> = None;
    for c in (approx_c - 1)..=(approx_c + 1) {
        for r in (approx_r - 1)..=(approx_r + 1) {
            let h = Hex::new(c, r);
            if !game.in_bounds(h) {
                continue;
            }
            let (cx, cy) = hex_center_px(c - camera_col, r - camera_row, c, zoom);
            let dx = px - cx as f32;
            let dy = py - cy as f32;
            let d2 = dx * dx + dy * dy;
            if d2 <= r_px * r_px * 1.15 && best.map(|b| d2 < b.1).unwrap_or(true) {
                best = Some((h, d2));
            }
        }
    }
    best.map(|(h, _)| h)
}

fn hex_center_px(c_off: i32, r_off: i32, actual_col: i32, zoom: f32) -> (i32, i32) {
    let dx = (BASE_HEX_DX * zoom).round() as i32;
    let dy = (BASE_HEX_DY * zoom).round() as i32;
    let odd_y = dy / 2;
    let cx = MARGIN_X + c_off * dx;
    let cy = MARGIN_Y + r_off * dy + (actual_col & 1) * odd_y;
    (cx, cy)
}

fn compute_render_hash(area: Rect, app: &App, game: &GameState) -> u64 {
    let mut h = DefaultHasher::new();
    area.width.hash(&mut h);
    area.height.hash(&mut h);
    app.gfx_zoom_idx.hash(&mut h);
    game.turn.hash(&mut h);
    game.fow_enabled.hash(&mut h);
    game.visible_hexes.len().hash(&mut h);
    game.explored_hexes.len().hash(&mut h);
    app.cursor.hash(&mut h);
    app.camera_col.hash(&mut h);
    app.camera_row.hash(&mut h);
    app.selected_unit_id.hash(&mut h);
    app.reachable.len().hash(&mut h);
    app.attackable_hexes.len().hash(&mut h);
    app.ai_highlight_actor.hash(&mut h);
    app.ai_highlight_target.hash(&mut h);
    app.ai_highlight_is_attack.hash(&mut h);
    for u in &game.units {
        u.id.hash(&mut h);
        u.pos.hash(&mut h);
        u.strength.hash(&mut h);
        u.has_moved.hash(&mut h);
        u.has_attacked.hash(&mut h);
        u.experience.hash(&mut h);
        u.type_id.hash(&mut h);
    }
    for o in game.objectives.values() {
        o.pos.hash(&mut h);
        matches!(o.owner, Some(Side::Player)).hash(&mut h);
        matches!(o.owner, Some(Side::Enemy)).hash(&mut h);
    }
    h.finish()
}

fn render_pixel_map(img_w: u32, img_h: u32, app: &App, game: &GameState) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(img_w, img_h, Rgba([14, 16, 20, 255]));
    let zoom = app.gfx_zoom();
    let hex_r = BASE_HEX_R * zoom;
    let dx = (BASE_HEX_DX * zoom).round() as i32;
    let dy = (BASE_HEX_DY * zoom).round() as i32;

    let vis_cols = ((img_w as i32) / dx.max(1) + 3).min(game.width as i32);
    let vis_rows = ((img_h as i32) / dy.max(1) + 3).min(game.height as i32);

    let mut overlay_hexes: Vec<(Hex, [u8; 4], i32)> = Vec::new();

    // Pass 1: Terrain fills + subtle pixel texture
    for r_off in -1..vis_rows {
        let row = app.camera_row + r_off;
        if row < 0 || row >= game.height as i32 {
            continue;
        }
        for c_off in -1..vis_cols {
            let col = app.camera_col + c_off;
            if col < 0 || col >= game.width as i32 {
                continue;
            }
            let hex = Hex::new(col, row);
            let (cx, cy) = hex_center_px(c_off, r_off, col, zoom);
            let visible = game.is_visible_to_player(hex);
            let explored = game.is_explored_by_player(hex);
            let terrain = game.terrain_at(hex);

            let base = if !explored {
                [20, 22, 28]
            } else {
                let t = pixel_terrain_rgb(terrain);
                if visible {
                    t
                } else {
                    [t[0] / 2, t[1] / 2, t[2] / 2]
                }
            };

            fill_hex(&mut img, cx, cy, hex_r + 0.6, base, hex, !explored);

            let grid_col = [
                base[0].saturating_sub(18),
                base[1].saturating_sub(18),
                base[2].saturating_sub(18),
                135,
            ];
            draw_hex_outline(&mut img, cx, cy, hex_r, grid_col, 1);
        }
    }

    // Pass 2: Auto-tiled continuous rivers & roads + terrain pixel-art details
    for r_off in -1..vis_rows {
        let row = app.camera_row + r_off;
        if row < 0 || row >= game.height as i32 {
            continue;
        }
        for c_off in -1..vis_cols {
            let col = app.camera_col + c_off;
            if col < 0 || col >= game.width as i32 {
                continue;
            }
            let hex = Hex::new(col, row);
            if !game.is_explored_by_player(hex) {
                continue;
            }
            let visible = game.is_visible_to_player(hex);
            let terrain = game.terrain_at(hex);
            let (cx, cy) = hex_center_px(c_off, r_off, col, zoom);

            draw_pixel_connections(&mut img, cx, cy, hex, app, game, terrain, visible, zoom);
            draw_terrain_art(&mut img, cx, cy, terrain, visible, hex, zoom);
        }
    }

    // Pass 3: Tactical tint overlays, objectives, and unit counters
    for r_off in -1..vis_rows {
        let row = app.camera_row + r_off;
        if row < 0 || row >= game.height as i32 {
            continue;
        }
        for c_off in -1..vis_cols {
            let col = app.camera_col + c_off;
            if col < 0 || col >= game.width as i32 {
                continue;
            }
            let hex = Hex::new(col, row);
            let (cx, cy) = hex_center_px(c_off, r_off, col, zoom);
            let visible = game.is_visible_to_player(hex);
            let explored = game.is_explored_by_player(hex);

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

            let b_thick = (2.0 * zoom).round().clamp(2.0, 4.0) as i32;
            if is_reachable {
                tint_hex(&mut img, cx, cy, hex_r - 1.0, [40, 195, 235, 78]);
                overlay_hexes.push((hex, [80, 225, 250, 220], b_thick));
            }
            if is_attackable {
                tint_hex(&mut img, cx, cy, hex_r - 1.0, [235, 45, 50, 105]);
                overlay_hexes.push((hex, [255, 85, 85, 255], b_thick));
            }
            if is_selected {
                tint_hex(&mut img, cx, cy, hex_r - 1.0, [45, 215, 105, 85]);
                overlay_hexes.push((hex, [95, 250, 140, 255], b_thick));
            }
            if is_ai_target {
                let c = if app.ai_highlight_is_attack {
                    [245, 55, 55, 130]
                } else {
                    [210, 150, 50, 75]
                };
                tint_hex(&mut img, cx, cy, hex_r - 1.0, c);
                overlay_hexes.push((hex, [c[0], c[1], c[2], 255], b_thick));
            }
            if is_ai_actor {
                tint_hex(&mut img, cx, cy, hex_r - 1.0, [245, 135, 45, 110]);
                overlay_hexes.push((hex, [255, 175, 65, 255], b_thick));
            }
            if is_cursor {
                tint_hex(&mut img, cx, cy, hex_r - 1.0, [255, 235, 110, 48]);
                overlay_hexes.push((hex, [255, 232, 95, 255], b_thick + 1));
            }

            if explored {
                if let Some(obj) = game.objectives.get(&hex) {
                    let oy = cy - (15.0 * zoom).round() as i32;
                    draw_objective_marker(
                        &mut img,
                        cx,
                        oy,
                        obj.owner,
                        obj.is_victory_hex,
                        obj.is_deploy_hex,
                        zoom,
                    );
                }
            }

            if let Some(unit) = game
                .unit_at(hex)
                .filter(|u| u.side == Side::Player || visible)
            {
                draw_unit_counter(&mut img, cx, cy, unit, game, zoom);
            }
        }
    }

    // Pass 4: Crisp highlight borders on top
    for (hex, color, thickness) in overlay_hexes {
        let (cx, cy) = hex_center_px(
            hex.col - app.camera_col,
            hex.row - app.camera_row,
            hex.col,
            zoom,
        );
        draw_hex_outline(&mut img, cx, cy, hex_r - 0.5, color, thickness);
    }

    img
}

/// Renders a crisp pixel-art title banner for the Main Menu (`BLITZTERM` over sunset battlefield).
fn render_title_banner(w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    let wi = w as i32;
    let hi = h as i32;

    // Dramatic sunset gradient sky + distant rolling hills
    for y in 0..hi {
        let t = y as f32 / hi.max(1) as f32;
        let sky = if t < 0.65 {
            let k = t / 0.65;
            [
                (28.0 + 95.0 * k) as u8,
                (26.0 + 48.0 * k) as u8,
                (52.0 + 18.0 * (1.0 - k)) as u8,
            ]
        } else {
            let k = (t - 0.65) / 0.35;
            [
                (123.0 - 75.0 * k) as u8,
                (74.0 - 38.0 * k) as u8,
                (34.0 - 14.0 * k) as u8,
            ]
        };
        for x in 0..wi {
            img.put_pixel(x as u32, y as u32, Rgba([sky[0], sky[1], sky[2], 255]));
        }
    }

    // Distant silhouette hills + foreground ridge
    for x in 0..wi {
        let xf = x as f32 / wi.max(1) as f32;
        let hill1 = (hi as f32 * (0.64 + 0.08 * (xf * 7.5).sin() + 0.04 * (xf * 15.0).cos())) as i32;
        let hill2 = (hi as f32 * (0.78 + 0.06 * (xf * 5.2 + 1.2).sin())) as i32;
        for y in hill1.clamp(0, hi)..hi {
            img.put_pixel(x as u32, y as u32, Rgba([44, 38, 46, 255]));
        }
        for y in hill2.clamp(0, hi)..hi {
            img.put_pixel(x as u32, y as u32, Rgba([26, 36, 28, 255]));
        }
    }

    // Subtle battlefield cannon silhouettes & flags on left and right edges
    let ground_y = (hi as f32 * 0.78) as i32;
    for side_x in [wi / 10, wi - wi / 10] {
        // Flagpole & fluttering banner
        draw_line(&mut img, side_x, ground_y - 22, side_x, ground_y + 2, [220, 210, 185, 255], 1);
        let flag_col = if side_x < wi / 2 {
            [42, 108, 225, 255]
        } else {
            [215, 52, 56, 255]
        };
        fill_rect(&mut img, side_x + 1, ground_y - 22, 14, 9, flag_col);
        fill_rect(&mut img, side_x + 1, ground_y - 19, 14, 3, [245, 245, 245, 220]);
    }

    // Crisp pixel-art "BLITZTERM" title centered with drop shadow
    let title = "BLITZTERM";
    let scale = ((hi / 14).clamp(2, 6)).min((wi / (title.len() as i32 * 7)).max(2));
    let char_adv = 6 * scale;
    let total_w = title.len() as i32 * char_adv - scale;
    let start_x = (wi - total_w) / 2;
    let start_y = (hi - 7 * scale) / 2 - (hi / 16);

    draw_text_5x7(&mut img, start_x + scale / 2 + 1, start_y + scale / 2 + 1, title, scale, [16, 12, 18, 220]);
    draw_text_5x7(&mut img, start_x, start_y, title, scale, [255, 218, 82, 255]);

    img
}

/// Renders a thematic pixel-art campaign preview card for the Main Menu details panel.
fn render_campaign_card(w: u32, h: u32, campaign_id: &str, _era: &str) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    let wi = w as i32;
    let hi = h as i32;

    // Sky + battlefield ground
    let horizon = (hi as f32 * 0.56) as i32;
    for y in 0..hi {
        let col = if y < horizon {
            let k = y as f32 / horizon.max(1) as f32;
            [
                (48.0 + 70.0 * k) as u8,
                (76.0 + 52.0 * k) as u8,
                (126.0 + 36.0 * k) as u8,
            ]
        } else {
            let k = (y - horizon) as f32 / (hi - horizon).max(1) as f32;
            [
                (76.0 - 26.0 * k) as u8,
                (112.0 - 34.0 * k) as u8,
                (58.0 - 18.0 * k) as u8,
            ]
        };
        for x in 0..wi {
            img.put_pixel(x as u32, y as u32, Rgba([col[0], col[1], col[2], 255]));
        }
    }

    // Rolling Pratzen-like hills
    for x in 0..wi {
        let xf = x as f32 / wi.max(1) as f32;
        let hy = horizon - (hi as f32 * 0.14 * (xf * 4.2).sin().abs()) as i32;
        for y in hy.clamp(0, hi)..horizon {
            img.put_pixel(x as u32, y as u32, Rgba([64, 92, 54, 255]));
        }
    }

    // Gunsmoke clouds
    for (cx, cy, r) in [
        (wi / 4, horizon - 4, hi / 8),
        (wi / 2, horizon - 8, hi / 7),
        ((wi * 3) / 4, horizon - 3, hi / 9),
    ] {
        fill_circle(&mut img, cx, cy, r.max(4), [225, 222, 214, 155]);
        fill_circle(&mut img, cx + r / 2, cy + 2, (r * 3 / 4).max(3), [240, 238, 232, 130]);
    }

    // Mini marching infantry lines & cannons (blue left vs red right)
    let row_y = horizon + (hi - horizon) / 2;
    for i in 0..4 {
        let lx = wi / 6 + i * (wi / 14);
        fill_rect(&mut img, lx, row_y - 6, 8, 10, [26, 68, 156, 255]);
        fill_rect(&mut img, lx + 1, row_y - 9, 6, 3, [235, 215, 185, 255]);
        let rx = wi - wi / 6 - i * (wi / 14);
        fill_rect(&mut img, rx, row_y - 6, 8, 10, [166, 34, 42, 255]);
        fill_rect(&mut img, rx + 1, row_y - 9, 6, 3, [235, 215, 185, 255]);
    }

    // Campaign-specific tricolor / flag emblem on top-left
    if campaign_id == "napoleonic" {
        fill_rect(&mut img, 10, 8, 8, 16, [24, 68, 168, 255]);
        fill_rect(&mut img, 18, 8, 8, 16, [242, 244, 248, 255]);
        fill_rect(&mut img, 26, 8, 8, 16, [202, 38, 46, 255]);
        draw_line(&mut img, 9, 7, 9, 28, [230, 210, 140, 255], 1);
    }

    // Crisp dark frame around preview card
    fill_rect(&mut img, 0, 0, wi, 1, [90, 100, 115, 255]);
    fill_rect(&mut img, 0, hi - 1, wi, 1, [90, 100, 115, 255]);
    fill_rect(&mut img, 0, 0, 1, hi, [90, 100, 115, 255]);
    fill_rect(&mut img, wi - 1, 0, 1, hi, [90, 100, 115, 255]);

    img
}

fn pixel_terrain_rgb(t: TerrainType) -> [u8; 3] {
    match t {
        TerrainType::Clear => [82, 126, 68],
        TerrainType::Forest => [46, 94, 48],
        TerrainType::Hill => [136, 118, 72],
        TerrainType::Mountain => [118, 120, 130],
        TerrainType::Town => [146, 122, 88],
        TerrainType::City => [154, 132, 102],
        TerrainType::Fort => [116, 98, 108],
        TerrainType::River => [44, 104, 172],
        TerrainType::Bridge => [128, 108, 76],
        TerrainType::Swamp => [58, 102, 92],
        TerrainType::Road => [144, 128, 92],
        TerrainType::Water => [30, 76, 146],
    }
}

fn hex_vertices(cx: i32, cy: i32, r: f32) -> [(f32, f32); 6] {
    let mut pts = [(0.0, 0.0); 6];
    for (i, pt) in pts.iter_mut().enumerate() {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_3;
        *pt = (cx as f32 + r * angle.cos(), cy as f32 + r * angle.sin());
    }
    pts
}

fn inside_flat_hex(dx: f32, dy: f32, r: f32) -> bool {
    let ax = dx.abs();
    let ay = dy.abs();
    let h = r * 0.866_025_4;
    if ay > h || ax > r {
        return false;
    }
    (0.866_025_4 * ax + 0.5 * ay) <= h
}

fn fill_hex(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, base: [u8; 3], hex: Hex, fog: bool) {
    let min_x = (cx - r.ceil() as i32).max(0);
    let max_x = (cx + r.ceil() as i32).min(img.width() as i32 - 1);
    let min_y = (cy - r.ceil() as i32).max(0);
    let max_y = (cy + r.ceil() as i32).min(img.height() as i32 - 1);

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if inside_flat_hex((x - cx) as f32, (y - cy) as f32, r) {
                let n = ((x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ hex.col) as u32)
                    .wrapping_mul(2_654_435_761);
                let delta = if fog {
                    if (x + y) % 6 == 0 { 5 } else { 0 }
                } else {
                    ((n >> 24) % 11) as i16 - 5
                };
                let c = Rgba([
                    (base[0] as i16 + delta).clamp(0, 255) as u8,
                    (base[1] as i16 + delta).clamp(0, 255) as u8,
                    (base[2] as i16 + delta).clamp(0, 255) as u8,
                    255,
                ]);
                img.put_pixel(x as u32, y as u32, c);
            }
        }
    }
}

fn tint_hex(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, tint: [u8; 4]) {
    let min_x = (cx - r.ceil() as i32).max(0);
    let max_x = (cx + r.ceil() as i32).min(img.width() as i32 - 1);
    let min_y = (cy - r.ceil() as i32).max(0);
    let max_y = (cy + r.ceil() as i32).min(img.height() as i32 - 1);
    let a = tint[3] as f32 / 255.0;
    let inv = 1.0 - a;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if inside_flat_hex((x - cx) as f32, (y - cy) as f32, r) {
                let p = img.get_pixel(x as u32, y as u32);
                img.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba([
                        (p[0] as f32 * inv + tint[0] as f32 * a) as u8,
                        (p[1] as f32 * inv + tint[1] as f32 * a) as u8,
                        (p[2] as f32 * inv + tint[2] as f32 * a) as u8,
                        255,
                    ]),
                );
            }
        }
    }
}

fn blend_px(img: &mut RgbaImage, x: i32, y: i32, col: [u8; 4]) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    if col[3] == 255 {
        img.put_pixel(x as u32, y as u32, Rgba(col));
        return;
    }
    let a = col[3] as f32 / 255.0;
    let inv = 1.0 - a;
    let p = img.get_pixel(x as u32, y as u32);
    img.put_pixel(
        x as u32,
        y as u32,
        Rgba([
            (p[0] as f32 * inv + col[0] as f32 * a) as u8,
            (p[1] as f32 * inv + col[1] as f32 * a) as u8,
            (p[2] as f32 * inv + col[2] as f32 * a) as u8,
            255,
        ]),
    );
}

fn draw_line(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, col: [u8; 4], thick: i32) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let steps = dx.max(dy).max(1);
    let r = thick / 2;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
        let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
        for oy in -r..=r {
            for ox in -r..=r {
                if ox * ox + oy * oy <= r * r + 1 {
                    blend_px(img, x + ox, y + oy, col);
                }
            }
        }
    }
}

fn draw_hex_outline(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, col: [u8; 4], thick: i32) {
    let pts = hex_vertices(cx, cy, r);
    for i in 0..6 {
        let a = pts[i];
        let b = pts[(i + 1) % 6];
        draw_line(
            img,
            a.0.round() as i32,
            a.1.round() as i32,
            b.0.round() as i32,
            b.1.round() as i32,
            col,
            thick,
        );
    }
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, col: [u8; 4]) {
    for yy in y..(y + h) {
        for xx in x..(x + w) {
            blend_px(img, xx, yy, col);
        }
    }
}

fn fill_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, col: [u8; 4]) {
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                blend_px(img, cx + dx, cy + dy, col);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pixel_connections(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    hex: Hex,
    app: &App,
    game: &GameState,
    terrain: TerrainType,
    visible: bool,
    zoom: f32,
) {
    let is_water = matches!(terrain, TerrainType::River | TerrainType::Water | TerrainType::Bridge);
    let is_road = matches!(
        terrain,
        TerrainType::Road | TerrainType::Bridge | TerrainType::Town | TerrainType::City
    );
    if !is_water && !is_road {
        return;
    }

    let dim = if visible { 1.0 } else { 0.5 };
    let river_col = [(38.0 * dim) as u8, (112.0 * dim) as u8, (192.0 * dim) as u8, 255];
    let road_col = [(175.0 * dim) as u8, (152.0 * dim) as u8, (104.0 * dim) as u8, 255];
    let rw = (7.0 * zoom).round().max(4.0) as i32;
    let rdw = (4.0 * zoom).round().max(2.0) as i32;

    for nb in hex.neighbors() {
        if !game.in_bounds(nb) || !game.is_explored_by_player(nb) {
            continue;
        }
        let nt = game.terrain_at(nb);
        let (nx, ny) = hex_center_px(nb.col - app.camera_col, nb.row - app.camera_row, nb.col, zoom);
        let mx = (cx + nx) / 2;
        let my = (cy + ny) / 2;

        if is_water && matches!(nt, TerrainType::River | TerrainType::Water | TerrainType::Bridge) {
            draw_line(img, cx, cy, mx, my, river_col, rw);
        }
        if is_road
            && matches!(
                nt,
                TerrainType::Road | TerrainType::Bridge | TerrainType::Town | TerrainType::City
            )
        {
            draw_line(img, cx, cy, mx, my, road_col, rdw);
        }
    }
}

fn sc(val: i32, zoom: f32) -> i32 {
    (val as f32 * zoom).round() as i32
}

fn draw_terrain_art(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    terrain: TerrainType,
    visible: bool,
    hex: Hex,
    zoom: f32,
) {
    let d = |c: [u8; 3]| -> [u8; 4] {
        if visible {
            [c[0], c[1], c[2], 255]
        } else {
            [c[0] / 2, c[1] / 2, c[2] / 2, 255]
        }
    };

    match terrain {
        TerrainType::Forest => {
            let trees = [(-10, -4), (8, -6), (-2, 6), (11, 5)];
            for (ox, oy) in trees {
                let tx = cx + sc(ox, zoom) + ((hex.col + oy) % 2);
                let ty = cy + sc(oy, zoom);
                fill_rect(img, tx - 1, ty + sc(2, zoom), sc(2, zoom).max(2), sc(4, zoom).max(3), d([72, 48, 30]));
                fill_circle(img, tx, ty - 1, sc(5, zoom).max(3), d([22, 68, 28]));
                fill_circle(img, tx - 1, ty - sc(3, zoom), sc(3, zoom).max(2), d([48, 122, 46]));
            }
        }
        TerrainType::Hill => {
            fill_circle(img, cx - sc(5, zoom), cy + sc(3, zoom), sc(9, zoom).max(5), d([114, 96, 56]));
            fill_circle(img, cx + sc(6, zoom), cy + sc(4, zoom), sc(7, zoom).max(4), d([118, 100, 60]));
            fill_circle(img, cx - sc(6, zoom), cy + sc(1, zoom), sc(6, zoom).max(3), d([164, 144, 92]));
            fill_circle(img, cx + sc(5, zoom), cy + sc(2, zoom), sc(5, zoom).max(3), d([158, 138, 88]));
        }
        TerrainType::Mountain => {
            let h = sc(16, zoom).max(10);
            for dy in 0..h {
                fill_rect(img, cx - dy, cy - sc(10, zoom) + dy, dy * 2 + 1, 1, d([98, 100, 112]));
                if dy < h / 3 {
                    fill_rect(img, cx - dy / 2, cy - sc(10, zoom) + dy, dy + 1, 1, d([228, 234, 244]));
                }
            }
        }
        TerrainType::Town | TerrainType::City => {
            let count = if terrain == TerrainType::City { 4 } else { 2 };
            let spots = [(-10, -2), (4, -4), (-4, 6), (9, 5)];
            for &(ox, oy) in &spots[..count] {
                let bx = cx + sc(ox, zoom);
                let by = cy + sc(oy, zoom);
                fill_rect(img, bx - sc(4, zoom), by, sc(8, zoom).max(6), sc(6, zoom).max(5), d([210, 194, 164]));
                fill_rect(img, bx - sc(5, zoom), by - sc(3, zoom), sc(10, zoom).max(8), sc(3, zoom).max(2), d([168, 62, 48]));
                fill_rect(img, bx - 1, by + sc(2, zoom), sc(2, zoom).max(2), sc(3, zoom).max(2), d([72, 54, 42]));
            }
        }
        TerrainType::Fort => {
            fill_rect(img, cx - sc(12, zoom), cy - sc(8, zoom), sc(24, zoom), sc(16, zoom), d([98, 92, 102]));
            fill_rect(img, cx - sc(10, zoom), cy - sc(6, zoom), sc(20, zoom), sc(12, zoom), d([142, 134, 144]));
            for ox in [-12, -4, 4, 10] {
                fill_rect(img, cx + sc(ox, zoom), cy - sc(10, zoom), sc(4, zoom).max(3), sc(3, zoom).max(2), d([178, 170, 180]));
            }
        }
        TerrainType::Bridge => {
            fill_rect(img, cx - sc(12, zoom), cy - sc(4, zoom), sc(24, zoom), sc(8, zoom), d([156, 116, 66]));
            fill_rect(img, cx - sc(12, zoom), cy - sc(5, zoom), sc(24, zoom), sc(2, zoom).max(2), d([198, 162, 102]));
            fill_rect(img, cx - sc(12, zoom), cy + sc(4, zoom), sc(24, zoom), sc(2, zoom).max(2), d([110, 78, 42]));
        }
        TerrainType::River | TerrainType::Water => {
            for ox in [-9, 1, -4] {
                draw_line(
                    img,
                    cx + sc(ox, zoom),
                    cy - sc(3, zoom),
                    cx + sc(ox + 6, zoom),
                    cy - sc(3, zoom),
                    d([115, 195, 250]),
                    1,
                );
                draw_line(
                    img,
                    cx + sc(ox + 2, zoom),
                    cy + sc(4, zoom),
                    cx + sc(ox + 8, zoom),
                    cy + sc(4, zoom),
                    d([115, 195, 250]),
                    1,
                );
            }
        }
        TerrainType::Swamp => {
            fill_circle(img, cx - sc(6, zoom), cy + sc(2, zoom), sc(5, zoom).max(3), d([32, 76, 86]));
            fill_circle(img, cx + sc(6, zoom), cy - 1, sc(4, zoom).max(3), d([32, 76, 86]));
            for ox in [-8, 0, 7] {
                fill_rect(img, cx + sc(ox, zoom), cy - sc(4, zoom), sc(1, zoom).max(1), sc(6, zoom).max(4), d([98, 152, 82]));
            }
        }
        TerrainType::Road => {
            fill_circle(img, cx, cy, sc(3, zoom).max(2), d([182, 160, 112]));
        }
        TerrainType::Clear => {}
    }
}

fn draw_objective_marker(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    owner: Option<Side>,
    is_victory: bool,
    is_deploy: bool,
    zoom: f32,
) {
    let col = match owner {
        Some(Side::Player) => [95, 185, 255, 255],
        Some(Side::Enemy) => [255, 90, 90, 255],
        None => [240, 240, 240, 255],
    };
    let s = zoom.round().clamp(1.0, 2.0) as i32;
    if is_victory {
        fill_rect(img, cx - s, cy - 4 * s, 3 * s, 9 * s, [255, 220, 65, 255]);
        fill_rect(img, cx - 4 * s, cy - s, 9 * s, 3 * s, [255, 220, 65, 255]);
        fill_rect(img, cx - 2 * s, cy - 2 * s, 5 * s, 5 * s, col);
    }
    if is_deploy {
        let dx = if is_victory { cx + 9 * s } else { cx };
        fill_rect(img, dx - s, cy - 3 * s, 3 * s, 7 * s, col);
        fill_rect(img, dx - 3 * s, cy - s, 7 * s, 3 * s, col);
    }
}

fn draw_unit_counter(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    unit: &crate::game::Unit,
    game: &GameState,
    zoom: f32,
) {
    let ut = game.unit_type(&unit.type_id);
    let can_act = unit.side == Side::Player && game.unit_can_act(unit);

    let (top_col, bot_col) = if unit.side == Side::Player {
        let base: [u8; 3] = if unit.is_core {
            [24, 68, 156]
        } else {
            [44, 92, 128]
        };
        let top: [u8; 3] = if can_act {
            base
        } else {
            [base[0] / 2 + 12, base[1] / 2 + 12, base[2] / 2 + 16]
        };
        (
            [top[0], top[1], top[2], 255],
            [
                top[0].saturating_sub(14),
                top[1].saturating_sub(28),
                top[2].saturating_sub(42),
                255,
            ],
        )
    } else {
        ([156, 30, 38, 255], [96, 18, 22, 255])
    };

    // Larger, bolder counter proportional to zoom!
    let w = sc(38, zoom).max(30);
    let h = sc(28, zoom).max(22);
    let top_h = (h * 60) / 100;
    let bot_h = h - top_h;
    let x0 = cx - w / 2;
    let y0 = cy - h / 2 + sc(3, zoom);

    fill_rect(img, x0 + 2, y0 + 2, w, h, [0, 0, 0, 125]);
    fill_rect(img, x0, y0, w, top_h, top_col);
    fill_rect(img, x0, y0 + top_h, w, bot_h, bot_col);
    // Crisp bevel
    fill_rect(img, x0, y0, w, 1, [235, 240, 250, 175]);
    fill_rect(img, x0, y0, 1, h, [235, 240, 250, 150]);
    fill_rect(img, x0, y0 + h - 1, w, 1, [10, 12, 18, 220]);
    fill_rect(img, x0 + w - 1, y0, 1, h, [10, 12, 18, 220]);

    // Bold scaled pixel-art unit class sprite
    draw_class_sprite(img, cx, y0 + top_h / 2, ut.class, [248, 250, 255, 255], zoom);

    // Strength digits in bottom-left (scaled 1x or 2x for crisp readability!)
    let str_col = if unit.strength <= 3 {
        [255, 105, 105, 255]
    } else if unit.side == Side::Player && unit.is_core {
        [255, 224, 92, 255]
    } else if unit.side == Side::Player {
        [205, 215, 225, 255]
    } else {
        [255, 255, 255, 255]
    };
    let font_scale = if zoom >= 1.25 { 2 } else { 1 };
    let num_y = y0 + top_h + (bot_h - 5 * font_scale).max(0) / 2;
    draw_number_3x5(img, x0 + sc(3, zoom), num_y, unit.strength, font_scale, str_col);

    // Action dot for player units
    let dot_r = if zoom >= 1.5 { 4 } else if zoom >= 1.2 { 3 } else { 2 };
    let mid_bot_y = y0 + top_h + bot_h / 2;
    if unit.side == Side::Player {
        let dot_col = if !unit.has_moved {
            [80, 245, 115, 255]
        } else if !unit.has_attacked && !game.attackable_targets(unit.id).is_empty() {
            [255, 85, 85, 255]
        } else {
            [20, 22, 28, 255]
        };
        fill_circle(img, x0 + (w * 58) / 100, mid_bot_y, dot_r, dot_col);
    }

    // Color-coded veteran star
    let stars = unit.stars();
    if stars > 0 {
        let sc_col = match stars {
            1 => [205, 135, 75, 255],
            2 => [220, 230, 240, 255],
            3 => [255, 218, 65, 255],
            4 => [85, 235, 245, 255],
            _ => [235, 115, 255, 255],
        };
        let sx = x0 + (w * 82) / 100;
        let ss = if zoom >= 1.3 { 2 } else { 1 };
        fill_rect(img, sx - ss / 2, mid_bot_y - 2 * ss, ss.max(1), 5 * ss, sc_col);
        fill_rect(img, sx - 2 * ss, mid_bot_y - ss / 2, 5 * ss, ss.max(1), sc_col);
        fill_rect(img, sx - ss, mid_bot_y - ss, 3 * ss, 3 * ss, sc_col);
    }
}

fn draw_class_sprite(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    class: UnitClass,
    col: [u8; 4],
    zoom: f32,
) {
    let th = if zoom >= 1.25 { 2 } else { 1 };
    let gold = [255, 224, 85, 255];
    match class {
        UnitClass::Infantry => {
            draw_line(img, cx - sc(9, zoom), cy - sc(5, zoom), cx + sc(9, zoom), cy + sc(5, zoom), col, th);
            draw_line(img, cx - sc(9, zoom), cy + sc(5, zoom), cx + sc(9, zoom), cy - sc(5, zoom), col, th);
            fill_rect(img, cx - sc(10, zoom), cy - sc(6, zoom), sc(21, zoom), 1, [255, 255, 255, 130]);
            fill_rect(img, cx - sc(10, zoom), cy + sc(6, zoom), sc(21, zoom), 1, [255, 255, 255, 130]);
        }
        UnitClass::EliteInfantry => {
            fill_rect(img, cx - sc(8, zoom), cy + sc(2, zoom), sc(17, zoom), sc(3, zoom).max(2), gold);
            fill_rect(img, cx - sc(8, zoom), cy - sc(3, zoom), sc(3, zoom).max(2), sc(5, zoom), gold);
            fill_rect(img, cx - sc(1, zoom), cy - sc(6, zoom), sc(3, zoom).max(2), sc(8, zoom), gold);
            fill_rect(img, cx + sc(6, zoom), cy - sc(3, zoom), sc(3, zoom).max(2), sc(5, zoom), gold);
        }
        UnitClass::Skirmisher => {
            draw_line(img, cx - sc(8, zoom), cy, cx + sc(8, zoom), cy, col, th);
            draw_line(img, cx, cy - sc(6, zoom), cx, cy + sc(6, zoom), col, th);
            fill_circle(img, cx, cy, sc(4, zoom).max(3), [255, 255, 255, 110]);
        }
        UnitClass::Cavalry => {
            draw_line(img, cx - sc(10, zoom), cy + sc(5, zoom), cx + sc(10, zoom), cy - sc(5, zoom), col, th + 1);
            fill_rect(img, cx + sc(6, zoom), cy - sc(6, zoom), sc(5, zoom).max(3), sc(4, zoom).max(3), gold);
        }
        UnitClass::Artillery => {
            draw_line(img, cx - sc(9, zoom), cy + sc(1, zoom), cx + sc(9, zoom), cy - sc(4, zoom), col, th + 1);
            fill_circle(img, cx - sc(2, zoom), cy + sc(2, zoom), sc(4, zoom).max(3), gold);
        }
        UnitClass::Armor => {
            fill_rect(img, cx - sc(9, zoom), cy, sc(18, zoom), sc(5, zoom).max(3), col);
            fill_rect(img, cx - sc(5, zoom), cy - sc(4, zoom), sc(10, zoom), sc(4, zoom).max(3), col);
            fill_rect(img, cx + sc(3, zoom), cy - sc(3, zoom), sc(8, zoom), sc(2, zoom).max(2), col);
        }
        UnitClass::Fortification => {
            fill_rect(img, cx - sc(8, zoom), cy - sc(2, zoom), sc(17, zoom), sc(8, zoom), col);
            for ox in [-8, -2, 4, 7] {
                fill_rect(img, cx + sc(ox, zoom), cy - sc(6, zoom), sc(3, zoom).max(2), sc(4, zoom).max(2), col);
            }
        }
    }
}

fn draw_digit_3x5(img: &mut RgbaImage, x: i32, y: i32, d: u8, scale: i32, col: [u8; 4]) {
    let glyph: [u8; 5] = match d {
        0 => [0b111, 0b101, 0b101, 0b101, 0b111],
        1 => [0b010, 0b110, 0b010, 0b010, 0b111],
        2 => [0b111, 0b001, 0b111, 0b100, 0b111],
        3 => [0b111, 0b001, 0b111, 0b001, 0b111],
        4 => [0b101, 0b101, 0b111, 0b001, 0b001],
        5 => [0b111, 0b100, 0b111, 0b001, 0b111],
        6 => [0b111, 0b100, 0b111, 0b101, 0b111],
        7 => [0b111, 0b001, 0b001, 0b010, 0b010],
        8 => [0b111, 0b101, 0b111, 0b101, 0b111],
        _ => [0b111, 0b101, 0b111, 0b001, 0b111],
    };
    for (row, bits) in glyph.iter().enumerate() {
        for col_i in 0..3 {
            if (bits >> (2 - col_i)) & 1 == 1 {
                fill_rect(img, x + col_i * scale, y + row as i32 * scale, scale, scale, col);
            }
        }
    }
}

fn draw_number_3x5(img: &mut RgbaImage, x: i32, y: i32, val: i32, scale: i32, col: [u8; 4]) {
    let v = val.clamp(0, 99) as u8;
    if v >= 10 {
        draw_digit_3x5(img, x, y, v / 10, scale, col);
        draw_digit_3x5(img, x + 4 * scale, y, v % 10, scale, col);
    } else {
        draw_digit_3x5(img, x + 2 * scale, y, v, scale, col);
    }
}

/// Crisp 5x7 uppercase bitmap font for pixel-art title banner.
fn draw_text_5x7(img: &mut RgbaImage, x: i32, y: i32, text: &str, scale: i32, col: [u8; 4]) {
    let mut cx = x;
    for ch in text.chars() {
        let rows: [u8; 7] = match ch {
            'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
            'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
            'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
            'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
            'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
            'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
            'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
            'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
            _ => [0; 7],
        };
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    fill_rect(img, cx + rx * scale, y + ry as i32 * scale, scale, scale, col);
                }
            }
        }
        cx += 6 * scale;
    }
}
