use crate::app::App;
use crate::data::{CampaignTheme, SpriteKind, TerrainType};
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
    game.deployment_phase.hash(&mut h);
    game.weather.label().hash(&mut h);
    game.visible_hexes.len().hash(&mut h);
    game.explored_hexes.len().hash(&mut h);
    app.gfx_cursor.hash(&mut h);
    app.camera_col.hash(&mut h);
    app.camera_row.hash(&mut h);
    app.air_layer.hash(&mut h);
    app.selected_unit_id.hash(&mut h);
    app.reachable.len().hash(&mut h);
    app.transport_reachable.len().hash(&mut h);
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
        u.embarked.hash(&mut h);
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

            let theme = game.campaign.meta.theme;
            let base = if !explored {
                if theme == CampaignTheme::Space {
                    [8, 10, 18]
                } else {
                    [20, 22, 28]
                }
            } else {
                let t = pixel_terrain_rgb(terrain, theme);
                if visible {
                    t
                } else {
                    [t[0] / 2, t[1] / 2, t[2] / 2]
                }
            };

            fill_hex(&mut img, cx, cy, hex_r + 0.6, base, hex, !explored);

            let grid_col = if theme == CampaignTheme::Space {
                [
                    base[0].saturating_add(16),
                    base[1].saturating_add(20),
                    base[2].saturating_add(30),
                    135,
                ]
            } else {
                [
                    base[0].saturating_sub(18),
                    base[1].saturating_sub(18),
                    base[2].saturating_sub(18),
                    135,
                ]
            };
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
            draw_terrain_art(
                &mut img,
                cx,
                cy,
                terrain,
                game.campaign.meta.theme,
                visible,
                hex,
                zoom,
            );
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

            let is_cursor = app.gfx_cursor == Some(hex) && !app.is_ai_animating();
            let is_ai_actor = app.ai_highlight_actor == Some(hex);
            let is_ai_target = app.ai_highlight_target == Some(hex);
            let is_selected = app
                .selected_unit_id
                .and_then(|id| game.unit_by_id(id))
                .map(|u| u.pos == hex)
                .unwrap_or(false);
            let is_attackable = app.attackable_hexes.contains(&hex);
            let is_reachable = app.reachable.contains_key(&hex);
            let is_transport_reachable = app.transport_reachable.contains_key(&hex);
            let is_deploy_zone = game.deployment_phase && game.deployment_hexes.contains(&hex);

            let b_thick = (2.0 * zoom).round().clamp(2.0, 4.0) as i32;
            if is_deploy_zone {
                tint_hex(&mut img, cx, cy, hex_r - 1.0, [175, 85, 225, 72]);
                overlay_hexes.push((hex, [210, 130, 250, 215], b_thick));
            }
            if is_transport_reachable {
                tint_hex(&mut img, cx, cy, hex_r - 1.0, [240, 180, 55, 66]);
                overlay_hexes.push((hex, [255, 205, 85, 215], b_thick));
            }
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
                .unit_at_layer(hex, app.air_layer)
                .filter(|u| u.side == Side::Player || visible)
            {
                let has_other_layer = game
                    .unit_at_exact_layer(hex, !game.unit_is_air(unit))
                    .filter(|u| u.side == Side::Player || visible)
                    .is_some();
                draw_unit_counter(&mut img, cx, cy, unit, game, zoom, has_other_layer);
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

const EMBEDDED_TITLE_BANNER: &[u8] = include_bytes!("../assets/title_banner.jpg");
const EMBEDDED_NAPOLEONIC_PREVIEW: &[u8] = include_bytes!("../campaigns/napoleonic/preview.jpg");

/// Renders the Main Menu title banner from the high-craft pixel-art asset, cleanly cropped and
/// fitted to the terminal banner rectangle so the "BLITZTERM" logo stays centered and crisp.
fn render_title_banner(w: u32, h: u32) -> RgbaImage {
    let loaded = image::open("assets/title_banner.jpg")
        .or_else(|_| image::load_from_memory(EMBEDDED_TITLE_BANNER));

    if let Ok(src) = loaded {
        let sw = src.width();
        let sh = src.height();
        // Crop vertical band keeping the BLITZTERM title, golden sunset, hex ridge, cannons & cavalry
        let crop_y = (sh as f32 * 0.12) as u32;
        let crop_h = ((sh as f32 * 0.68) as u32).min(sh.saturating_sub(crop_y)).max(1);
        let cropped = src.crop_imm(0, crop_y, sw, crop_h);

        // Fit inside target (w, h) preserving aspect ratio if banner is extra wide,
        // otherwise cover-crop gently so it fills the header without distortion.
        let mut rgba = if (w as f32 / h.max(1) as f32) > (sw as f32 / crop_h as f32) * 1.15 {
            // Very wide terminal: scale to match height and center on twilight sky backdrop
            let scaled = cropped.resize(w, h, image::imageops::FilterType::Lanczos3).to_rgba8();
            let mut canvas = RgbaImage::new(w, h);
            for y in 0..h {
                let k = y as f32 / h.max(1) as f32;
                let bg = Rgba([
                    (22.0 + 36.0 * k) as u8,
                    (18.0 + 20.0 * k) as u8,
                    (36.0 - 10.0 * k) as u8,
                    255,
                ]);
                for x in 0..w {
                    canvas.put_pixel(x, y, bg);
                }
            }
            let ox = (w.saturating_sub(scaled.width())) / 2;
            let oy = (h.saturating_sub(scaled.height())) / 2;
            image::imageops::overlay(&mut canvas, &scaled, ox as i64, oy as i64);
            canvas
        } else {
            cropped
                .resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
                .to_rgba8()
        };

        // Subtle golden top/bottom border accent
        let wi = w as i32;
        let hi = h as i32;
        fill_rect(&mut rgba, 0, 0, wi, 1, [210, 170, 72, 220]);
        fill_rect(&mut rgba, 0, hi - 1, wi, 1, [210, 170, 72, 220]);
        return rgba;
    }

    // Fallback if asset decoding fails
    let mut img = RgbaImage::new(w, h);
    let wi = w as i32;
    let hi = h as i32;
    for y in 0..hi {
        for x in 0..wi {
            img.put_pixel(x as u32, y as u32, Rgba([28, 26, 48, 255]));
        }
    }
    let title = "BLITZTERM";
    let scale = ((hi / 14).clamp(2, 6)).min((wi / (title.len() as i32 * 7)).max(2));
    let total_w = title.len() as i32 * 6 * scale - scale;
    draw_text_5x7(
        &mut img,
        (wi - total_w) / 2,
        (hi - 7 * scale) / 2,
        title,
        scale,
        [255, 218, 82, 255],
    );
    img
}

/// Renders a thematic pixel-art campaign preview card for the Main Menu details panel.
/// Automatically loads `campaigns/<id>/preview.jpg` (or `.png`) when present.
fn render_campaign_card(w: u32, h: u32, campaign_id: &str, _era: &str) -> RgbaImage {
    let jpg_path = format!("campaigns/{}/preview.jpg", campaign_id);
    let png_path = format!("campaigns/{}/preview.png", campaign_id);
    let loaded = image::open(&jpg_path)
        .or_else(|_| image::open(&png_path))
        .or_else(|e| {
            if campaign_id == "napoleonic" {
                image::load_from_memory(EMBEDDED_NAPOLEONIC_PREVIEW)
            } else {
                Err(e)
            }
        });

    if let Ok(src) = loaded {
        let mut rgba = src
            .resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        let wi = w as i32;
        let hi = h as i32;
        fill_rect(&mut rgba, 0, 0, wi, 1, [160, 140, 92, 220]);
        fill_rect(&mut rgba, 0, hi - 1, wi, 1, [160, 140, 92, 220]);
        fill_rect(&mut rgba, 0, 0, 1, hi, [160, 140, 92, 220]);
        fill_rect(&mut rgba, wi - 1, 0, 1, hi, [160, 140, 92, 220]);
        return rgba;
    }

    // Procedural fallback for future campaigns without a custom preview image yet
    let mut img = RgbaImage::new(w, h);
    let wi = w as i32;
    let hi = h as i32;
    let horizon = (hi as f32 * 0.56) as i32;
    for y in 0..hi {
        let col = if y < horizon {
            let k = y as f32 / horizon.max(1) as f32;
            [(48.0 + 70.0 * k) as u8, (76.0 + 52.0 * k) as u8, (126.0 + 36.0 * k) as u8]
        } else {
            let k = (y - horizon) as f32 / (hi - horizon).max(1) as f32;
            [(76.0 - 26.0 * k) as u8, (112.0 - 34.0 * k) as u8, (58.0 - 18.0 * k) as u8]
        };
        for x in 0..wi {
            img.put_pixel(x as u32, y as u32, Rgba([col[0], col[1], col[2], 255]));
        }
    }
    fill_rect(&mut img, 0, 0, wi, 1, [90, 100, 115, 255]);
    fill_rect(&mut img, 0, hi - 1, wi, 1, [90, 100, 115, 255]);
    fill_rect(&mut img, 0, 0, 1, hi, [90, 100, 115, 255]);
    fill_rect(&mut img, wi - 1, 0, 1, hi, [90, 100, 115, 255]);
    img
}

fn pixel_terrain_rgb(t: TerrainType, theme: CampaignTheme) -> [u8; 3] {
    if theme == CampaignTheme::Space {
        return match t {
            TerrainType::Clear => [12, 16, 28],
            TerrainType::Forest => [24, 28, 38],
            TerrainType::Hill => [38, 24, 56],
            TerrainType::Mountain => [34, 36, 44],
            TerrainType::Town => [24, 34, 52],
            TerrainType::City => [30, 40, 62],
            TerrainType::Fort => [46, 28, 52],
            TerrainType::River => [30, 18, 42],
            TerrainType::Bridge => [20, 42, 60],
            TerrainType::Swamp => [22, 42, 48],
            TerrainType::Road => [18, 28, 46],
            TerrainType::Water => [6, 8, 16],
            TerrainType::Airfield => [36, 46, 62],
        };
    }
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
        TerrainType::Airfield => [116, 126, 112],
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
    let is_space = game.campaign.meta.theme == CampaignTheme::Space;
    let river_col = if is_space {
        [(145.0 * dim) as u8, (55.0 * dim) as u8, (95.0 * dim) as u8, 220]
    } else {
        [(38.0 * dim) as u8, (112.0 * dim) as u8, (192.0 * dim) as u8, 255]
    };
    let road_col = if is_space {
        [(55.0 * dim) as u8, (165.0 * dim) as u8, (215.0 * dim) as u8, 220]
    } else {
        [(175.0 * dim) as u8, (152.0 * dim) as u8, (104.0 * dim) as u8, 255]
    };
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

#[allow(clippy::too_many_arguments)]
fn draw_terrain_art(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    terrain: TerrainType,
    theme: CampaignTheme,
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

    if theme == CampaignTheme::Space {
        // Subtle deterministic background stars in every explored space hex
        let seed = (hex.col.wrapping_mul(37) ^ hex.row.wrapping_mul(91)).abs();
        let stars = [
            (((seed * 13) % 24) - 12, ((seed * 7) % 18) - 9, [215, 228, 255]),
            (((seed * 29 + 5) % 24) - 12, ((seed * 17 + 3) % 18) - 9, [160, 195, 245]),
            (((seed * 43 + 11) % 22) - 11, ((seed * 23 + 7) % 16) - 8, [255, 232, 185]),
        ];
        for (sx, sy, col) in stars {
            fill_rect(img, cx + sc(sx, zoom), cy + sc(sy, zoom), 1, 1, d(col));
        }

        match terrain {
            TerrainType::Forest => {
                // Asteroid belt: irregular rocky asteroids with sunlit highlights
                let rocks = [(-9, -4, 4), (7, -5, 5), (-3, 6, 4), (9, 5, 3)];
                for (ox, oy, r) in rocks {
                    let rx = cx + sc(ox, zoom) + ((hex.col + oy) % 2);
                    let ry = cy + sc(oy, zoom);
                    fill_circle(img, rx, ry, sc(r, zoom).max(2), d([94, 88, 84]));
                    fill_circle(img, rx - 1, ry - 1, sc(r - 1, zoom).max(1), d([148, 140, 134]));
                }
            }
            TerrainType::Hill => {
                // Ion / Dust Nebula: glowing violet-blue wisps
                fill_circle(img, cx - sc(6, zoom), cy - sc(2, zoom), sc(8, zoom).max(4), d([86, 52, 132]));
                fill_circle(img, cx + sc(6, zoom), cy + sc(3, zoom), sc(7, zoom).max(4), d([64, 78, 146]));
                fill_circle(img, cx, cy, sc(5, zoom).max(3), d([128, 84, 182]));
            }
            TerrainType::Mountain => {
                // Large planetoid / impassable debris moon
                fill_circle(img, cx, cy, sc(11, zoom).max(7), d([98, 92, 96]));
                fill_circle(img, cx - sc(3, zoom), cy - sc(3, zoom), sc(7, zoom).max(4), d([136, 130, 134]));
                fill_circle(img, cx + sc(3, zoom), cy + sc(2, zoom), sc(3, zoom).max(2), d([64, 60, 66]));
            }
            TerrainType::Town | TerrainType::City => {
                // Orbital Station / Colony Hub with solar arrays (City also has planet arc)
                if terrain == TerrainType::City {
                    fill_circle(img, cx - sc(4, zoom), cy + sc(2, zoom), sc(9, zoom).max(6), d([58, 108, 168]));
                    fill_circle(img, cx - sc(6, zoom), cy, sc(5, zoom).max(3), d([104, 168, 224]));
                }
                fill_rect(img, cx - sc(11, zoom), cy - sc(2, zoom), sc(22, zoom), sc(4, zoom).max(2), d([68, 132, 196]));
                fill_rect(img, cx - sc(4, zoom), cy - sc(5, zoom), sc(8, zoom).max(5), sc(10, zoom).max(6), d([188, 198, 214]));
                fill_rect(img, cx - sc(1, zoom), cy - sc(1, zoom), sc(3, zoom).max(2), sc(3, zoom).max(2), d([95, 235, 255]));
            }
            TerrainType::Fort => {
                // Orbital Railgun Defense Platform
                fill_rect(img, cx - sc(10, zoom), cy - sc(6, zoom), sc(20, zoom), sc(12, zoom), d([84, 92, 110]));
                fill_rect(img, cx - sc(6, zoom), cy - sc(4, zoom), sc(12, zoom), sc(8, zoom), d([142, 152, 172]));
                fill_rect(img, cx - sc(2, zoom), cy - sc(2, zoom), sc(4, zoom).max(3), sc(4, zoom).max(3), d([95, 235, 255]));
            }
            TerrainType::Bridge => {
                // Safe transit gate / navigation beacon
                fill_rect(img, cx - sc(8, zoom), cy - sc(2, zoom), sc(16, zoom), sc(4, zoom).max(2), d([75, 205, 240]));
                fill_circle(img, cx, cy, sc(3, zoom).max(2), d([225, 250, 255]));
            }
            TerrainType::River => {
                // Minefield / radiation belt
                for (ox, oy) in [(-8, -3), (2, -4), (8, 2), (-4, 5)] {
                    fill_circle(img, cx + sc(ox, zoom), cy + sc(oy, zoom), sc(2, zoom).max(1), d([235, 82, 92]));
                }
            }
            TerrainType::Swamp => {
                // Sensor interference anomaly
                draw_hex_outline(img, cx, cy, sc(9, zoom) as f32, d([75, 195, 205]), 1);
                fill_circle(img, cx, cy, sc(3, zoom).max(2), d([105, 225, 235]));
            }
            TerrainType::Road => {
                fill_circle(img, cx, cy, sc(2, zoom).max(2), d([85, 205, 245]));
            }
            TerrainType::Airfield => {
                fill_rect(img, cx - sc(12, zoom), cy - sc(3, zoom), sc(24, zoom), sc(6, zoom).max(4), d([78, 92, 118]));
                for ox in [-8, -2, 4] {
                    fill_rect(img, cx + sc(ox, zoom), cy, sc(4, zoom).max(2), sc(1, zoom).max(1), d([140, 235, 255]));
                }
            }
            TerrainType::Clear | TerrainType::Water => {}
        }
        return;
    }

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
        TerrainType::Airfield => {
            // Concrete runway with dashed white centerline + small hangar
            fill_rect(img, cx - sc(13, zoom), cy - sc(3, zoom), sc(26, zoom), sc(6, zoom).max(4), d([86, 90, 96]));
            for ox in [-9, -2, 5] {
                fill_rect(img, cx + sc(ox, zoom), cy, sc(4, zoom).max(2), sc(1, zoom).max(1), d([235, 238, 245]));
            }
            fill_rect(img, cx - sc(6, zoom), cy - sc(9, zoom), sc(10, zoom).max(6), sc(5, zoom).max(3), d([164, 158, 146]));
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
    has_other_layer: bool,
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
    let w = sc(40, zoom).max(32);
    let h = sc(30, zoom).max(24);
    let top_h = (h * 64) / 100;
    let bot_h = h - top_h;
    let x0 = cx - w / 2;
    let y0 = cy - h / 2 + sc(2, zoom);

    fill_rect(img, x0 + 2, y0 + 2, w, h, [0, 0, 0, 135]);
    fill_rect(img, x0, y0, w, top_h, top_col);
    fill_rect(img, x0, y0 + top_h, w, bot_h, bot_col);
    // Crisp bevel & divider (or bright cyan aura frame for command/support aura sources!)
    let is_aura_source = ut.aura_bonus > 0;
    let is_aura_buffed = !is_aura_source && game.aura_bonus_for(unit.id) > 0;
    if is_aura_source {
        let aura_col = [95, 235, 255, 255];
        fill_rect(img, x0, y0, w, 2, aura_col);
        fill_rect(img, x0, y0 + h - 2, w, 2, aura_col);
        fill_rect(img, x0, y0, 2, h, aura_col);
        fill_rect(img, x0 + w - 2, y0, 2, h, aura_col);
        fill_rect(img, x0 + 2, y0 + top_h, w - 4, 1, [12, 14, 20, 140]);
    } else {
        fill_rect(img, x0, y0, w, 1, [235, 240, 250, 185]);
        fill_rect(img, x0, y0, 1, h, [235, 240, 250, 155]);
        fill_rect(img, x0 + 1, y0 + top_h, w - 2, 1, [12, 14, 20, 140]);
        fill_rect(img, x0, y0 + h - 1, w, 1, [10, 12, 18, 225]);
        fill_rect(img, x0 + w - 1, y0, 1, h, [10, 12, 18, 225]);
    }

    // High-contrast handcrafted pixel-art unit subtype sprite with 1px dark outline
    let eff_ut = game.unit_effective_type(unit);
    draw_unit_sprite(img, cx, y0 + top_h / 2, eff_ut.resolved_sprite(), top_h - 2, w - 4);

    // Top-right cyan diamond indicator for aura sources (large) and buffed adjacent allies (small)
    if is_aura_source || is_aura_buffed {
        let ax = x0 + w - sc(5, zoom).max(4);
        let ay = y0 + sc(4, zoom).max(3);
        let r = if is_aura_source {
            if zoom >= 1.4 { 3 } else { 2 }
        } else {
            if zoom >= 1.5 { 2 } else { 1 }
        };
        let col = if is_aura_source {
            [115, 245, 255, 255]
        } else {
            [85, 215, 240, 235]
        };
        fill_rect(img, ax, ay - r, 1, 2 * r + 1, col);
        fill_rect(img, ax - r, ay, 2 * r + 1, 1, col);
        if is_aura_source && r >= 2 {
            fill_rect(img, ax - 1, ay - 1, 3, 3, [235, 252, 255, 255]);
        }
    }

    // Top-left gold dual-layer badge if another unit shares this hex in the opposite (Ground/Air) layer
    if has_other_layer {
        let lx = x0 + sc(4, zoom).max(3);
        let ly = y0 + sc(4, zoom).max(3);
        let r = if zoom >= 1.4 { 3 } else { 2 };
        fill_rect(img, lx - r, ly - r, 2 * r + 1, 2 * r + 1, [20, 22, 30, 235]);
        fill_rect(img, lx - r + 1, ly - r + 1, 2 * r - 1, 2 * r - 1, [255, 228, 95, 255]);
    }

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

    // Action dot for player units (magenta = Recon Move ready, green = move ready, red = attack only, none = done)
    let dot_r = if zoom >= 1.5 { 4 } else if zoom >= 1.2 { 3 } else { 2 };
    let mid_bot_y = y0 + top_h + bot_h / 2;
    if unit.side == Side::Player {
        let dot_col = if !unit.has_moved {
            if ut.has_recon_move() {
                Some([245, 95, 255, 255])
            } else {
                Some([80, 245, 115, 255])
            }
        } else if !unit.has_attacked && !game.attackable_targets(unit.id).is_empty() {
            Some([255, 85, 85, 255])
        } else {
            None
        };
        if let Some(col) = dot_col {
            fill_circle(img, x0 + (w * 58) / 100, mid_bot_y, dot_r, col);
        }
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

/// Draws a handcrafted pixel-art unit subtype icon with crisp 1px dark outline and shading,
/// nearest-neighbor scaled to fit cleanly inside the counter's top badge area.
fn draw_unit_sprite(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    kind: SpriteKind,
    max_h: i32,
    max_w: i32,
) {
    // Legend:
    // '.' transparent
    // 'K' dark outline          [14, 16, 24]
    // 'L' bright highlight      [252, 252, 255]
    // 'M' mid steel / silver    [198, 210, 226]
    // 'S' dark steel / slate    [92, 104, 122]
    // 'G' rich gold / brass     [252, 206, 62]
    // 'W' warm wood / bronze    [186, 120, 58]
    // 'D' dark wood / leather   [124, 76, 36]
    // 'R' crimson accent        [238, 62, 68]
    // 'C' cyan water / glass    [95, 215, 245]
    let sprite: &[&str] = match kind {
        // Volunteers / Militia (28x16): clean single diagonal musket with gleaming bayonet
        SpriteKind::MilitiaInfantry => &[
            "......................KKK...",
            ".....................KLLK...",
            "....................KLLMK...",
            "...................KMMK.....",
            "..................KMMK......",
            ".................KMMK.......",
            "................KMMK........",
            "...............KMMK.........",
            "..............KGGK..........",
            ".............KWWWK..........",
            "...........KKWWWK...........",
            ".........KKWWDDK............",
            ".......KKWDDDDK.............",
            "......KDDDDDDK..............",
            ".....KDDDDKKK...............",
            ".....KKKK...................",
        ],
        // Regular Line / Rifled Infantry: bold crossed bayoneted rifles
        SpriteKind::LineInfantry => &[
            ".KK..............KK.",
            "KLLK............KLLK",
            ".KLMK..........KMLK.",
            "..KMMK........KMMK..",
            "...KMMK......KMMK...",
            "....KMMK....KMMK....",
            ".....KMMK..KMMK.....",
            "......KMMKKMMK......",
            ".....KWWKKKKWWK.....",
            "....KWWWKKKKWWWK....",
            "...KWWWK....KWWWK...",
            "...KKKK......KKKK...",
        ],
        // Elite / Guard Infantry: imperial golden crown with crimson jewels
        SpriteKind::EliteGuard => &[
            ".........KK.........",
            "........KLLK........",
            "..KK....KGGK....KK..",
            ".KLLK...KGGK...KLLK.",
            ".KGGK..KGGGGK..KGGK.",
            "..KGGKKGGRRGGKKGGK..",
            "..KGGGGGGRRGGGGGGK..",
            "...KGGRGGRRGGRGGK...",
            "...KGGGGGGGGGGGGK...",
            "...KLLLLLLLLLLLLK...",
            "...KWWWWWWWWWWWWK...",
            "....KKKKKKKKKKKK....",
        ],
        // Skirmisher / Sharpshooter / Recon (28x16): true circular crosshair optic with 4 protruding N/S/E/W ticks
        SpriteKind::Skirmisher => &[
            ".............KK.............",
            "...........KKLLKK...........",
            ".........KKLLKKLLKK.........",
            "........KLLK.LL.KLLK........",
            ".......KLLK..KK..KLLK.......",
            "......KLLK...KK...KLLK......",
            ".....KKLLK...KK...KLLKK.....",
            "....KLLLLKKKKRRKKKKLLLLK....",
            "....KLLLLKKKKRRKKKKLLLLK....",
            ".....KKLLK...KK...KLLKK.....",
            "......KLLK...KK...KLLK......",
            ".......KLLK..KK..KLLK.......",
            "........KLLK.LL.KLLK........",
            ".........KKLLKKLLKK.........",
            "...........KKLLKK...........",
            ".............KK.............",
        ],
        // Light Cavalry (Hussars / Cossacks / Scouts): agile white horse head with brown mane
        SpriteKind::LightCavalry => &[
            "........KKKK........",
            ".......KLLKK........",
            "......KLLLLKK.......",
            ".....KLLKLLWWK......",
            "....KLLLLLLWWWK.....",
            "...KLLLLGLLLWWWK....",
            "...KLLKKGGLLLWWK....",
            "...KKK..KGGLLWWK....",
            "........KMMLLWWK....",
            ".......KMMMMLLWK....",
            "......KMMMMMMMMK....",
            "......KKKKKKKKKK....",
        ],
        // Lancer / Repeating Cavalry (28x16): agile horse head + long diagonal lance with crimson-white swallowtail pennant
        SpriteKind::LancerCavalry => &[
            "......................KKKK..",
            ".....................KLLLLK.",
            "....................KLLRRRK.",
            ".......KKKK........KLLRRRRK.",
            "......KLLKK.......KWWKRRKK..",
            ".....KLLLLKK.....KWWK.LLK...",
            "....KLLKLLWWK...KWWK..KK....",
            "...KLLLLLLWWWK.KWWK.........",
            "..KLLLLGLLLWWWKWWK..........",
            "..KLLKKGGLLLWWWWK...........",
            "..KKK..KGGLLWWWK............",
            ".......KMMLLWWK.............",
            "......KMMMMWWK..............",
            ".....KMMMMWWK...............",
            "....KWWMMMMK................",
            "....KKKKKKKK................",
        ],
        // Heavy Cavalry (28x16): sharp bucket great-helm with crisp black T-visor slit, silver shading & sweeping crimson-gold plume
        SpriteKind::HeavyCavalry => &[
            "..........KKKKKKK...........",
            "........KKRRRRRRGGK.........",
            ".......KRRRRRRRRGGGKK.......",
            "........KKKKGGGGGGKK........",
            ".......KKKKKKKKKKKKKK.......",
            "......KLLLLLLLLMMMMMMK......",
            "......KLLMMMMMMMMMMMMK......",
            "......KLLKKKKKKKKKKMMK......",
            "......KLLMMLLKKMMSSMMK......",
            "......KLLMMMLKKMMSSMMK......",
            "......KLLMMMLKKMMSSMMK......",
            "......KMMMMMLKKMMSSMMK......",
            ".......KMMMMMKKMMSSMK.......",
            "........KGGGGGGGGGGK........",
            ".........KKKKKKKKKK.........",
            "............................",
        ],
        // Field Artillery (28x16): slim straight brass cannon barrel with flared muzzle, long wooden trail & crisp spoked wheel
        SpriteKind::FieldArtillery => &[
            "............................",
            "............................",
            "......................KKKK..",
            ".........KKKKKKKKKKKKKGGGGK.",
            "........KGGLLLLLLLLLLLGGGGK.",
            ".......KGGGGGGGGGGGGGGLLLLK.",
            "........KKKKKKKKKKKKKKGGGGK.",
            ".......KWWKKKKWWKKKK..KKKK..",
            "......KWWKKWWLLLLWWKK.......",
            ".....KWWKKWLLKKKKLLWKK......",
            "....KWWKKWWKKGGGGKKWWK......",
            "...KWWKK.KWLLKKKKLLWK.......",
            "..KWWKK...KWWLLLLWWK........",
            "..KKKK.....KKKKKKKK.........",
            "............................",
            "............................",
        ],
        // Heavy Rifled / Siege Artillery (28x16): long straight steel siege barrel, angular gun shield, heavy trail & wheel
        SpriteKind::HeavyRifledArtillery => &[
            "............................",
            ".................KK.........",
            "................KMMK..KKKK..",
            "........KKKKKKKKKMMKKKLLLLK.",
            ".......KSSLLLLLLLMMLLLLLLLK.",
            "......KSSMMMMMMMMMMMMMMMMMK.",
            ".......KSSSSSSSSSMMKKKKKKK..",
            "......KWWKKKKWWKKMMK........",
            ".....KWWKKWWLLLLWWKK........",
            "....KWWKKWLLKKKKLLWKK..KK...",
            "...KWWKKWWKKGGGGKKWWKKMMMMK.",
            "..KWWKK.KWLLKKKKLLWK.KSSSSSK",
            ".KWWKK...KWWLLLLWWK...KKKKK.",
            ".KKKK.....KKKKKKKK..........",
            "............................",
            "............................",
        ],
        // Horse Artillery (28x16): compact slim brass field gun with trail & spoked wheel + horizontal white speed lines
        SpriteKind::HorseArtillery => &[
            "............................",
            "............................",
            ".......................KKK..",
            "..KKKKKK....KKKKKKKKKKKGGGK.",
            ".KLLLLLLK..KGGLLLLLLLLLGGGK.",
            "..KKKKKK...KGGGGGGGGGGGLLLK.",
            "....KKKK....KKKKKKKKKKKGGGK.",
            "...KLLLLK..KWWKKWWKK...KKK..",
            "....KKKK..KWWKWLLLLWK.......",
            "..KKKKKK.KWWKWLKKKKLWK......",
            ".KLLLLLLKWWKWWKGGGGKWWK.....",
            "..KKKKKK.KK.KWLKKKKLWK......",
            ".............KWLLLLWK.......",
            "..............KKKKKK........",
            "............................",
            "............................",
        ],
        // Wooden Gunboat (Timberclad / Cottonclad): tall smokestack, wooden brown hull & waves
        SpriteKind::Gunboat => &[
            "........KK..KK......",
            ".......KLLKKSSK.....",
            "........KK.KSSK.....",
            "......KKKKKKSSKK....",
            ".....KWWWWWWWWWWK...",
            "....KWWLLWWLLWWWWK..",
            ".KKKWWWWWWWWWWWWWWKK",
            "KWWWWWWWWWWWWWWWWWWK",
            ".KDDDDDDDDDDDDDDDDK.",
            "..KKKKKKKKKKKKKKKK..",
            ".CC..CCC..CCC..CCC..",
            "....................",
        ],
        // Casemate River Ironclad (USS Cairo / CSS Virginia): sloped armored grey casemate, twin stacks & ram bow
        SpriteKind::RiverIronclad => &[
            ".......KK..KK.......",
            "......KSSKKSSK......",
            "......KSSKKSSK......",
            "....KKKSSSSSSKKK....",
            "...KSSMMMMMMMMSSK...",
            "..KSSMMGGMMGGMMSSK..",
            ".KSSMMMMMMMMMMMMSSKK",
            "KLLSSSSSSSSSSSSSSLLK",
            ".KSSSSSSSSSSSSSSSSK.",
            "..KKKKKKKKKKKKKKKK..",
            ".CC..CCC..CCC..CCC..",
            "....................",
        ],
        // Turreted Monitor (USS Monitor): iconic ultra-low flat deck + central round revolving turret & cannon
        SpriteKind::Monitor => &[
            "....................",
            "......KKKKKKKK......",
            ".....KLLLLLLLLK.....",
            ".....KMMMMMMMMKKKKK.",
            ".....KMMMMGGGGGGGGK.",
            ".....KMMMMMMMMKKKKK.",
            ".....KSSSSSSSSK.....",
            ".KKKKKKKKKKKKKKKKKK.",
            "KLLLLMMMMMMMMMMLLLLK",
            ".KKKKKKKKKKKKKKKKKK.",
            "CCC..CCC..CCC..CCC..",
            "....................",
        ],
        // Stone Fort / Redoubt / Farmstead: battlemented tower with arched gate
        SpriteKind::FortRedoubt => &[
            "..KKK...KKKK...KKK..",
            "..KLLK..KLLK..KLLK..",
            "..KLLKKKKLLKKKKLLK..",
            "..KLLLLLLLLLLLLLLK..",
            "..KMMKMMMMMMKMMMMK..",
            "..KMMMMMMMMMMMMMMK..",
            "..KMMMMKKKKKKMMMMK..",
            "..KMMMKSSSSSSKMMMK..",
            "..KMMMKSSSSSSKMMMK..",
            "..KMMMKSSSSSSKMMMK..",
            "..KSSSKSSSSSSKSSSK..",
            "..KKKKKKKKKKKKKKKK..",
        ],
        // Coastal / Siege Fort Battery (range 2): heavy bastion with protruding brass/steel siege cannon
        SpriteKind::CoastalBattery => &[
            "..........KKKKKKKK..",
            "..KKK...KKGGGGGGGGK.",
            "..KLLK..KGGLLLLGGGKK",
            "..KLLKKKKGGGGGGGGKK.",
            "..KLLLLLLLLKKKKKK...",
            "..KMMMMMMMMMMMMMK...",
            "..KMMMMKKKKKMMMMK...",
            "..KMMMKSSSSSKMMMK...",
            "..KMMMKSSSSSKMMMK...",
            "..KSSSKSSSSSKSSSK...",
            "..KKKKKKKKKKKKKKK...",
            "....................",
        ],
        // Armored Tank (future WW1/WW2 campaigns)
        SpriteKind::Tank => &[
            "....................",
            "......KKKKKK........",
            ".....KLLLLLLKKKKKKKK",
            "....KLLMMMMMGGGGGGGK",
            "....KMMMMMMMKKKKKKKK",
            "..KKKLLLLLLLLLKKK...",
            ".KLLMMMMMMMMMMMMMK..",
            ".KMMMMMMMMMMMMMMMK..",
            ".KSSKKKKKKKKKKKKSSK.",
            ".KSKGKGGKGGKGGKGKSK.",
            "..KKKKKKKKKKKKKKKK..",
            "....................",
        ],
        // Ancient Heavy Shield Infantry (28x16): tall crested scutum shield + crossed spears with steel points
        SpriteKind::ShieldInfantry => &[
            "...KK..................KK...",
            "..KLLK................KLLK..",
            "..KLMK...KKKKKKKKKK...KMLK..",
            "...KWWK.KGGGGGGGGGGK.KWWK...",
            "....KWWKGGRRRRRRRRGGKWWK....",
            ".....KWKGGRGLLLLGRGGKWK.....",
            "......KKGGRLGGGGLRGGKK......",
            ".......KGGRGGLLGGRGGK.......",
            ".......KGGRGLLLLGRGGK.......",
            ".......KGGRRRRRRRRGGK.......",
            ".......KGGGRRRRRRGGGK.......",
            "......KWWGGGGGGGGGGWWK......",
            ".....KWWKGGGGGGGGGGKWWK.....",
            "....KWWK..KKKKKKKK..KWWK....",
            "....KKK..............KKK....",
            "............................",
        ],
        // Ancient Archers / Slingers (28x16): classic ')' recurve bow with taut string on left & sharp triangular arrowhead
        SpriteKind::ArcherSkirmisher => &[
            "......KKKK..................",
            ".....KGGGGKK................",
            ".....KK..KWWKK..............",
            "......L....KWWKK............",
            "......L......KWWK...........",
            ".....KL.......KWWK...KK.....",
            "...KRRK........KWWK..KLLK...",
            "..KRRRRKKKKKKKKKWWKKKKMLLLK.",
            "..KRRRRKKKKKKKKKWWKKKKMLLLK.",
            "...KRRK........KWWK..KLLK...",
            ".....KL.......KWWK...KK.....",
            "......L......KWWK...........",
            "......L....KWWKK............",
            ".....KK..KWWKK..............",
            ".....KGGGGKK................",
            "......KKKK..................",
        ],
        // War Elephant (28x16): unmistakable elephant profile with long curved trunk, white tusks, big ear & howdah tower
        SpriteKind::WarElephant => &[
            "...........KK..KK..KK.......",
            "..........KWWKKWWKKWWK......",
            "..........KWWGGGGGGWWK......",
            ".....KKKKKKWWWWWWWWWWKK.....",
            "....KMMMMMMKKKKKKKKKKKKK....",
            "...KMMKMMSSKGGGGGGGGGGMMK...",
            "..KMMMMMSSSKGGRRRRRRGGMMMK..",
            "..KMMMMKSSSKGGRGGGGGRGMMMK..",
            ".KMMKKK.KKK.KGGGGGGGGKMMMK..",
            ".KMMK.KLLK...KMMMMMMMMMMK.K.",
            ".KMMKLLKK....KMMKKKKKMMK..K.",
            ".KMMKK.......KMMK...KMMK....",
            "..KMMK.......KMMK...KMMK....",
            "...KMMK......KMMK...KMMK....",
            "...KKKK......KKKK...KKKK....",
            "............................",
        ],
        // Ancient War Galley / Quinquereme (28x16): tall square billowing sail on yardarm, bronze ram prow & diagonal oars
        SpriteKind::AncientGalley => &[
            "......KKKKKKKKKKKKKKKK......",
            ".....KWWLLLLLLLLLLLLWWK.....",
            "......KLLLLLLLLLLLLLLK......",
            "......KLLLLRRRRRRLLLLK......",
            "......KLLLLLLLLLLLLLLK......",
            "......KLLLLLLLLLLLLLLK......",
            ".......KKKKKKKKKKKKKK.......",
            "..KK.........KWWK.......KK..",
            ".KWWK........KWWK......KWWK.",
            "KGGGKKKKKKKKKWWWWKKKKKKWWWK.",
            "KGGGGWWWWWWWWWWWWWWWWWWWWWK.",
            ".KKKKDDDDDDDDDDDDDDDDDDDDKK.",
            "....KLK..KLK..KLK..KLK......",
            "...KLK..KLK..KLK..KLK.......",
            ".CCC..CCCC..CCCC..CCCC..CC..",
            "............................",
        ],
        // Ancient Catapult / Onager (28x16): throwing arm with stone boulder, torsion frame & spoked wheels
        SpriteKind::Catapult => &[
            "....KKKK....................",
            "...KLLLLK...................",
            "...KMMMMK...................",
            "....KKKK....................",
            ".....KWWK....KKKK...........",
            "......KWWK..KWWWWK..........",
            ".......KWWKKWWKKWWK.........",
            "........KWWWWK..KWWK........",
            ".........KWWK....KWWKKK.....",
            "....KKKKKKKKKKKKKKKKWWWK....",
            "...KWWWWWWWWWWWWWWWWWWWWK...",
            "..KWWKKWWWWWWWWWWWWWWKKWWK..",
            "..KWKGGKWWWWWWWWWWWWKGGKWK..",
            "..KWWKKWWWWWWWWWWWWWWKKWWK..",
            "...KKKK.KKKKKKKKKKKK.KKKK...",
            "............................",
        ],
        // Heavy Monster / Troll (28x16): distinct horned troll head with red eyes & tusks, broad hunched shoulders & raised spiked club
        SpriteKind::HeavyMonster => &[
            ".......KK......KK....KKKK...",
            "......KLLK....KLLK..KWWLWK..",
            "......KMMKKKKKKMMK.KWWWLWWK.",
            "......KEEEEEEEEEKK.KWWWWWKK.",
            "......KERRKEEKRRK..KWWLWWK..",
            "......KEKLKEEKLLK..KWWWWK...",
            "....KKKEEEEEEEEEKKKWWWK.....",
            "...KEEEEEEEEEEEEEEKWWK......",
            "..KEEEKMEEEEEEEEMKKWK.......",
            "..KEEK.KDDDDDDDDK.KK........",
            "..KKK..KDWWWWWWWK...........",
            ".......KEEEEKKEEEK..........",
            "......KEEEEK..KEEEK.........",
            "......KEEEK....KEEEK........",
            ".....KEEEEK....KEEEEK.......",
            ".....KKKKK......KKKKK.......",
        ],
        // Dwarven Battle Axe (28x16): gleaming double-headed bearded battleaxe with golden shaft
        SpriteKind::DwarfAxe => &[
            "......KK....KK....KK........",
            ".....KLLKK.KGGK.KKLLK.......",
            "....KLLLLKKGGGGKKLLLLK......",
            "...KLLMMMLKGGGGKLMMMLLK.....",
            "...KLLMMMMKGGGGKMMMMLLK.....",
            "...KLLMMSSKGGGGKSSMMLLK.....",
            "....KLLMMMKGGGGKMMMLLK......",
            ".....KLLKKKGGGGKKKLLK.......",
            "......KK...KGGK...KK........",
            "...........KWWK.............",
            "...........KWWK.............",
            "...........KGGK.............",
            "...........KWWK.............",
            "...........KWWK.............",
            "..........KGGGGK............",
            "..........KKKKKK............",
        ],
        // Arcane Staff / Light Wizard (28x16): long diagonal wooden staff with golden crook cradling glowing cyan orb
        SpriteKind::ArcaneStaff => &[
            "..................KKKK......",
            ".................KGGGGKK....",
            "................KGGCCLLGK...",
            "...............KGGCLLLLCGK..",
            "...............KGGCCLLCCGK..",
            "...............KGGGGCCGGK...",
            "..............KWWGGGGGGK....",
            ".............KWWK.KKKK......",
            "............KWWK............",
            "...........KWWK.............",
            "..........KGGK..............",
            ".........KWWK...............",
            "........KWWK................",
            ".......KWWK.................",
            "......KGGK..................",
            "......KKK...................",
        ],
        // Dark Wraith / Ringwraith (28x16): tall billowing pointed-hood cloak with bright steel highlights & angled silver sword
        SpriteKind::DarkWraith => &[
            "..........KKKK..............",
            ".........KLLLLK..........KK.",
            "........KLLMMLLK........KLLK",
            ".......KLMKKKKMLK......KLLMK",
            "......KLMKKRRKKMLK....KLLMK.",
            "......KLMKKRRKKMLK...KLLMK..",
            ".......KLMKKKKMLK...KLLMK...",
            "......KLLMMMMMMLLK.KLLMK....",
            ".....KLLMMMMMMMMLLKGGMK.....",
            "....KLLMMSSSSSSMMLLGGK......",
            "....KLMSSSSSSSSSSMLKK.......",
            "...KLLMSSSSSSSSSSMLLK.......",
            "...KLMSSSSSSSSSSSSMLK.......",
            "..KLLMSSKKSSSSKKSSMLLK......",
            "..KMMKKK..KKKK..KKKMMK......",
            "..KKKK............KKKK......",
        ],
        // Expanse-style Agile Corvette (28x16): ultra-sleek narrow needle/dart with single bright Epstein drive
        SpriteKind::SpaceCorvette => &[
            "............................",
            "............................",
            "............................",
            "............................",
            ".............KKKK...........",
            ".......KKKKKKMMMMKKKK.......",
            "..CCC.KSSMMMMMMMMMMMMKKKK...",
            "CLLLLCKSSMMGGGGMMMMMMMMMLLK.",
            "CLLLLCKSSMMGGGGMMMMMMMMMLLK.",
            "..CCC.KSSMMMMMMMMMMMMKKKK...",
            ".......KKKKKKMMMMKKKK.......",
            ".............KKKK...........",
            "............................",
            "............................",
            "............................",
            "............................",
        ],
        // Expanse-style Missile Frigate (28x16): wide winged twin-boom delta silhouette with dual engines
        SpriteKind::SpaceFrigate => &[
            "............................",
            ".......KKKKKKKKK............",
            "..CC..KSSMMMMMMMK...........",
            ".CLCCKSSMMMMMMMMMK..........",
            "..CC..KKKKMMMMMMMK..........",
            "..........KMMMMMMKKKK.......",
            ".........KSSMMMMMMMMMKKKK...",
            "........KSSMMGGGGMMMMMMMMLK.",
            "........KSSMMGGGGMMMMMMMMLK.",
            ".........KSSMMMMMMMMMKKKK...",
            "..........KMMMMMMKKKK.......",
            "..CC..KKKKMMMMMMMK..........",
            ".CLCCKSSMMMMMMMMMK..........",
            "..CC..KSSMMMMMMMK...........",
            ".......KKKKKKKKK............",
            "............................",
        ],
        // Expanse-style Line Destroyer (28x16): aggressive twin-prong hammerhead bow + long central golden railgun barrel
        SpriteKind::SpaceDestroyer => &[
            "............................",
            "................KKKKKKK.....",
            "...............KMMMMMMMK....",
            "..CC...KKKKKKKKMMMMMMMMK....",
            ".CLCC.KSSMMMMMMMMMMMMMMK....",
            "..CC..KSSMMSSSSSSKKKKKK.....",
            "......KSSMMSSCCCCKKKKKKKKKK.",
            "......KSSMMSSCCCCGGGGGGGGLLK",
            "......KSSMMSSCCCCGGGGGGGGLLK",
            "......KSSMMSSCCCCKKKKKKKKKK.",
            "..CC..KSSMMSSSSSSKKKKKK.....",
            ".CLCC.KSSMMMMMMMMMMMMMMK....",
            "..CC...KKKKKKKKMMMMMMMMK....",
            "...............KMMMMMMMK....",
            "................KKKKKKK.....",
            "............................",
        ],
        // Expanse-style Missile Cruiser (28x16): extra-long slim full-width hull with dorsal fin & bright gold-white trim
        SpriteKind::SpaceCruiser => &[
            "............................",
            "............................",
            "..........KKKKKK............",
            ".........KMMMMMMKK..........",
            "...KKKKKKSMMMMMMMKKKKKKKK...",
            ".CKSSMMMMGGGGGGGGMMMMMMMMLK.",
            "CLKSSMMMMMMMMMMMMMMMMMMMMLLK",
            "CLKSSMMLLLLLLLLLLLLMMMMMMLLK",
            "CLKSSMMLLLLLLLLLLLLMMMMMMLLK",
            "CLKSSMMMMMMMMMMMMMMMMMMMMLLK",
            ".CKSSMMMMGGGGGGGGMMMMMMMMLK.",
            "...KKKKKKSMMMMMMMKKKKKKKK...",
            ".........KMMMMMMKK..........",
            "..........KKKKKK............",
            "............................",
            "............................",
        ],
        // Expanse-style Heavy Dreadnought (28x16): massive tall rectangular cathedral battleship filling vertical height + quad drives
        SpriteKind::SpaceDreadnought => &[
            "....KKKKKKKKKKKKKKKKKKK.....",
            "...KLLLLMMMMMMMMMMMMMLLK....",
            ".CKSSMMMMGGGGGGGGGGMMMMMK...",
            "CLKSSMMMMMMMMMMMMMMMMMMMLK..",
            ".CKSSMMSSSSSSSSSSSSMMMMMLK..",
            "CLKSSMMSSCCCCCCCCSSMMMMMLLK.",
            "CLKSSMMSSCCLLLLCCSSMMMMMLLK.",
            "CLKSSMMSSCCLLLLCCSSMMMMMLLK.",
            "CLKSSMMSSCCLLLLCCSSMMMMMLLK.",
            "CLKSSMMSSCCCCCCCCSSMMMMMLLK.",
            ".CKSSMMSSSSSSSSSSSSMMMMMLK..",
            "CLKSSMMMMMMMMMMMMMMMMMMMLK..",
            ".CKSSMMMMGGGGGGGGGGMMMMMK...",
            "...KLLLLMMMMMMMMMMMMMLLK....",
            "....KKKKKKKKKKKKKKKKKKK.....",
            "............................",
        ],
        // Expanse-style Stealth Frigate (28x16): faceted dark stealth dagger with crisp silver bevels & hot gold-white core
        SpriteKind::SpaceStealth => &[
            "............................",
            "............................",
            ".............KKKK...........",
            "..........KKKLLLLK..........",
            ".......KKKLLMMSSSSKK........",
            "....KKKLLMMSSKKKSSSSKK......",
            "..KKLLMMSSKKRRRRKKSSSSKK....",
            ".KLLMMSSKKRRGGLLRRKKSSSSK...",
            ".KLLMMSSKKRRGGLLRRKKSSSSK...",
            "..KKSSSSSSKKRRRRKKSSSSKK....",
            "....KKKSSSSSSKKKSSSSKK......",
            ".......KKKSSSSSSSSKK........",
            "..........KKKSSSSK..........",
            ".............KKKK...........",
            "............................",
            "............................",
        ],
        // Expanse-style Orbital Defense Station / Railgun Platform (28x16): rotating hub + solar wings + cyan core
        SpriteKind::SpaceStation => &[
            "...........KKKKKK...........",
            "..........KCCCCCCK..........",
            "..........KCSSSSCK..........",
            "..........KCCCCCCK..........",
            ".......KKKKSSSSSSKKKK.......",
            ".....KKSSMMMMMMMMMMSSKK.....",
            ".KKKKSMMMMSSCCCCSSMMMMSKKKK.",
            "KCCCCSMMMMSCCLLCCSMMMMSCCCCK",
            "KCCCCSMMMMSCCLLCCSMMMMSCCCCK",
            ".KKKKSMMMMSSCCCCSSMMMMSKKKK.",
            ".....KKSSMMMMMMMMMMSSKK.....",
            ".......KKKKSSSSSSKKKK.......",
            "..........KCCCCCCK..........",
            "..........KCSSSSCK..........",
            "..........KCCCCCCK..........",
            "...........KKKKKK...........",
        ],
        // Air Fighter (28x16): sleek swept-wing interceptor / prop fighter with cockpit & tailfin
        SpriteKind::FighterPlane => &[
            ".............KK.............",
            "............KLLK............",
            "...........KMMMMK...........",
            "...........KMMCCK...........",
            "..........KMMMMMMK..........",
            "......KKKKMMRRRRMMKKKK......",
            "...KKKMMMMMMMMMMMMMMMMKKK...",
            ".KKLLMMMMMMMMMMMMMMMMMMLLKK.",
            ".KKKKKKKKKKMMMMMMKKKKKKKKKK.",
            "..........KMMMMMMK..........",
            "..........KMMSSMMK..........",
            "...........KMMMMK...........",
            "........KKKKMMMMKKKK........",
            ".......KMMMMMMMMMMMMK.......",
            "........KKKKKMMKKKKK........",
            ".............KK.............",
        ],
        // Air Bomber (28x16): wide 4-engine heavy bomber with broad straight wings & distinct engine pods
        SpriteKind::BomberPlane => &[
            "............KKKK............",
            "...........KLLLLK...........",
            "...........KMCCMK...........",
            "....KK..KK.KMMMMK.KK..KK....",
            ".KKKKGKKGGKKMMMMKKGGKKGKKKK.",
            "KMMMMMMMMMMMMMMMMMMMMMMMMMMK",
            "KMMMRRMMGGMMMMMMMMGGMMRRMMMK",
            "KMMMMMMMMMMMMMMMMMMMMMMMMMMK",
            ".KKKKKSSKKSSMMMMSSKKSSKKKKK.",
            "....KK..KK.KMMMMK.KK..KK....",
            "...........KMMMMK...........",
            "...........KMMMMK...........",
            "......KKKKKKMMMMKKKKKK......",
            ".....KMMMMMMMMMMMMMMMMK.....",
            "......KKKKKKKKKKKKKKKK......",
            "............................",
        ],
        // Anti-Air Gun / Flak (28x16): twin parallel elevated Flak barrels + angular armored gun shield on cruciform base
        SpriteKind::AntiAirGun => &[
            "..................KK..KK....",
            ".................KLLKKLLK...",
            "................KMMKKMMK....",
            "...............KMMKKMMK.....",
            "..............KMMKKMMK......",
            "..........KKKKMMKKMMK.......",
            ".........KLLLMMMKKMK........",
            ".........KLLMMMMMMK.........",
            "........KLLMMMMGGMK.........",
            "........KLLMMMMMMMK.........",
            "........KSSMMMMMMSSK........",
            ".....KKKKSSSSSSSSSSKKKK.....",
            "....KGGGGSSSSSSSSSSGGGGK....",
            ".....KKKKKKKKKKKKKKKKKK.....",
            "............................",
            "............................",
        ],
        // Aircraft Carrier (28x16): crisp squared-off flat-top flight deck with dark tarmac, white dashed runway & tall offset island
        SpriteKind::AircraftCarrier => &[
            "................KKKKK.......",
            "...............KLLLLMK......",
            "...............KMGGMMK......",
            "..KKKKKKKKKKKKKKMMMMMKKKKK..",
            ".KSSSSSSSSSSSSSSMMMMMSSSSSK.",
            ".KSSSSSSSSSSSSSSSSSSSSSSSSK.",
            ".KSSLLLSSLLLSSLLLSSLLLSSSSK.",
            ".KSSSSSSSSSSSSSSSSSSSSSSSSK.",
            ".KSSMMSSSSSSSSSSSSSSSSMMSSK.",
            ".KSSSSSSSSSSSSSSSSSSSSSSSSK.",
            "..KKKKKKKKKKKKKKKKKKKKKKKK..",
            ".CCCC..CCCC..CCCC..CCCC..CC.",
            "............................",
            "............................",
            "............................",
            "............................",
        ],
        // Wheeled Military Truck Transport (28x16): sharp boxy rectangular cargo bed, vertical cab with tall windshield & large wheels
        SpriteKind::TruckTransport => &[
            "............................",
            "..KKKKKKKKKKKKKKKK..........",
            "..KWWWWWWWWWWWWWWK..KKKKK...",
            "..KWWLLWWLLWWLLWWK.KMMMMMK..",
            "..KWWWWWWWWWWWWWWK.KMMCCCK..",
            "..KWWDDWWDDWWDDWWK.KMMCCCKK.",
            "..KWWWWWWWWWWWWWWK.KMMMMMMMK",
            "..KWWDDWWDDWWDDWWKKKMMMMMMMK",
            "..KKKKKKKKKKKKKKKKKKMMMMMMMK",
            ".KSSSSSSSSSSSSSSSSSSSMMMMMMK",
            ".KKKKKSSKKKKKKKKKKKSSKKKKKK.",
            "....KSMMK.........KSMMK.....",
            "....KMLMK.........KMLMK.....",
            ".....KKK...........KKK......",
            "............................",
            "............................",
        ],
        // Armored Halftrack / APC (28x16): open-top armored troop bed, pintle MG, sloped engine hood, large front wheel & rear tracks
        SpriteKind::HalftrackTransport => &[
            "............................",
            "...............KKKKKKK......",
            "...............KMMK.........",
            "..............KKMMKK........",
            "..KKKKKKKKKKKKKMMCCKK.......",
            "..KLLLLLLLLLLLLMMMMMMKK.....",
            "..KMMMMMMMMMMMMMMMMMMMMKK...",
            "..KMMSSSSSSSSSSMMMMMMMMMMK..",
            "..KSSSSSSSSSSSSSSSSSSSSSSK..",
            "..KKKKKKKKKKKKKKKSSSSKKSSKK.",
            "..KSLLKLLKLLKLLKSK..KSLLMK..",
            "..KSMMKMMKMMKMMKSK..KMLMMK..",
            "...KKKKKKKKKKKKKK....KKKK...",
            "............................",
            "............................",
            "............................",
        ],
    };

    let src_h = sprite.len() as i32;
    let src_w = sprite[0].len() as i32;
    let scale_x = max_w as f32 / src_w as f32;
    let scale_y = max_h as f32 / src_h as f32;
    let scale = scale_x.min(scale_y).max(0.5);
    let dst_w = ((src_w as f32) * scale).round() as i32;
    let dst_h = ((src_h as f32) * scale).round() as i32;
    let x0 = cx - dst_w / 2;
    let y0 = cy - dst_h / 2;

    for dy in 0..dst_h {
        let sy = ((dy * src_h) / dst_h).clamp(0, src_h - 1) as usize;
        let row_bytes = sprite[sy].as_bytes();
        for dx in 0..dst_w {
            let sx = ((dx * src_w) / dst_w).clamp(0, src_w - 1) as usize;
            let col = match row_bytes[sx] {
                b'K' => [14, 16, 24, 255],
                b'L' => [252, 252, 255, 255],
                b'M' => [198, 210, 226, 255],
                b'S' => [92, 104, 122, 255],
                b'G' => [252, 206, 62, 255],
                b'W' => [186, 120, 58, 255],
                b'D' => [124, 76, 36, 255],
                b'R' => [238, 62, 68, 255],
                b'C' => [95, 215, 245, 255],
                b'E' => [116, 162, 74, 255],
                _ => continue,
            };
            blend_px(img, x0 + dx, y0 + dy, col);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_menu_assets_and_unit_sprites_render() {
        let banner = render_title_banner(640, 160);
        assert_eq!(banner.dimensions(), (640, 160));
        let card = render_campaign_card(480, 220, "napoleonic", "Napoleonic");
        assert_eq!(card.dimensions(), (480, 220));

        let kinds = [
            SpriteKind::MilitiaInfantry,
            SpriteKind::LineInfantry,
            SpriteKind::EliteGuard,
            SpriteKind::Skirmisher,
            SpriteKind::LightCavalry,
            SpriteKind::LancerCavalry,
            SpriteKind::HeavyCavalry,
            SpriteKind::FieldArtillery,
            SpriteKind::HeavyRifledArtillery,
            SpriteKind::HorseArtillery,
            SpriteKind::Gunboat,
            SpriteKind::RiverIronclad,
            SpriteKind::Monitor,
            SpriteKind::FortRedoubt,
            SpriteKind::CoastalBattery,
            SpriteKind::Tank,
            SpriteKind::ShieldInfantry,
            SpriteKind::ArcherSkirmisher,
            SpriteKind::WarElephant,
            SpriteKind::AncientGalley,
            SpriteKind::Catapult,
            SpriteKind::HeavyMonster,
            SpriteKind::DwarfAxe,
            SpriteKind::ArcaneStaff,
            SpriteKind::DarkWraith,
            SpriteKind::SpaceCorvette,
            SpriteKind::SpaceFrigate,
            SpriteKind::SpaceDestroyer,
            SpriteKind::SpaceCruiser,
            SpriteKind::SpaceDreadnought,
            SpriteKind::SpaceStealth,
            SpriteKind::SpaceStation,
            SpriteKind::FighterPlane,
            SpriteKind::BomberPlane,
            SpriteKind::AntiAirGun,
            SpriteKind::AircraftCarrier,
            SpriteKind::TruckTransport,
            SpriteKind::HalftrackTransport,
        ];
        // Render crisp 5-row preview sheet of all 38 unit subtype icons on blue & red counters
        let mut sheet = RgbaImage::from_pixel(720, 800, Rgba([22, 28, 42, 255]));
        for (i, &kind) in kinds.iter().enumerate() {
            let col_i = (i % 8) as i32;
            let row_i = (i / 8) as i32;
            let cx = 48 + col_i * 88;
            let by = 18 + row_i * 155;
            // Blue counter
            fill_rect(&mut sheet, cx - 32, by, 64, 48, [24, 68, 156, 255]);
            fill_rect(&mut sheet, cx - 32, by + 32, 64, 16, [14, 40, 114, 255]);
            draw_unit_sprite(&mut sheet, cx, by + 16, kind, 30, 60);
            // Red counter
            let ry = by + 62;
            fill_rect(&mut sheet, cx - 32, ry, 64, 48, [156, 30, 38, 255]);
            fill_rect(&mut sheet, cx - 32, ry + 32, 64, 16, [96, 18, 22, 255]);
            draw_unit_sprite(&mut sheet, cx, ry + 16, kind, 30, 60);
        }
        if let Ok(path) = std::env::var("BLITZTERM_DUMP_PREVIEW") {
            let _ = sheet.save(&path);
        }
    }
}
