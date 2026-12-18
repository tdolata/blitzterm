mod art;

pub use art::render_emblem;
mod sprites;
mod terrain;

use sprites::draw_unit_counter;
use terrain::{
    draw_hex_outline, draw_objective_marker, draw_pixel_connections,
    draw_terrain_art, fill_hex, fill_rect, pixel_terrain_rgb, tint_hex,
};

use crate::app::App;
use crate::data::CampaignTheme;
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
    /// Illustration pinned to the briefing order (separate cache: different size and framing).
    pub brief_picture_proto: Option<StatefulProtocol>,
    last_brief_key: (Rect, String),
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
            brief_picture_proto: None,
            last_brief_key: (Rect::default(), String::new()),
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

    /// Prepares the title banner for `area` and returns the rect to draw it into. The image is
    /// rendered at the exact pixel size of the area, so it always spans it fully and stays centred
    /// (an image smaller than the area would be pinned to its left edge by the terminal protocol).
    pub fn ensure_menu_banner(&mut self, area: Rect) -> Rect {
        if area.width == 0 || area.height == 0 {
            return area;
        }
        if self.menu_banner_proto.is_none() || self.last_banner_area != area {
            let (fw, fh) = self.font_size();
            let img_w = ((area.width as u32) * (fw.max(1) as u32)).min(8192);
            let img_h = ((area.height as u32) * (fh.max(1) as u32)).min(2048);
            let img = render_title_banner(img_w, img_h);
            self.menu_banner_proto = Some(
                self.picker
                    .new_resize_protocol(DynamicImage::ImageRgba8(img)),
            );
            self.last_banner_area = area;
        }
        area
    }

    /// Prepares the campaign illustration pinned to the briefing order: the full picture
    /// cover-fitted to `area` with a thin ink keyline (no fade — it sits on paper, not on the table).
    pub fn ensure_briefing_picture(&mut self, area: Rect, campaign_id: &str) -> bool {
        if area.width == 0 || area.height == 0 {
            return false;
        }
        let key = (area, campaign_id.to_string());
        if self.brief_picture_proto.is_none() || self.last_brief_key != key {
            let Some(src) = campaign_illustration(campaign_id) else {
                self.brief_picture_proto = None;
                return false;
            };
            let (fw, fh) = self.font_size();
            let w = (area.width as u32 * fw.max(1) as u32).min(4096);
            let h = (area.height as u32 * fh.max(1) as u32).min(4096);
            let mut img = DynamicImage::ImageRgba8(src)
                .resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
                .to_rgba8();
            let ink = [0x1D, 0x23, 0x1F, 255];
            let (wi, hi) = (w as i32, h as i32);
            fill_rect(&mut img, 0, 0, wi, 2, ink);
            fill_rect(&mut img, 0, hi - 2, wi, 2, ink);
            fill_rect(&mut img, 0, 0, 2, hi, ink);
            fill_rect(&mut img, wi - 2, 0, 2, hi, ink);
            self.brief_picture_proto = Some(self.picker.new_resize_protocol(DynamicImage::ImageRgba8(img)));
            self.last_brief_key = key;
        }
        true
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

#[allow(clippy::too_many_arguments)]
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
    let mut reach_xor: u64 = 0;
    for (&k, &v) in &app.reachable {
        let mut kh = DefaultHasher::new();
        k.hash(&mut kh);
        v.hash(&mut kh);
        reach_xor ^= kh.finish();
    }
    reach_xor.hash(&mut h);
    game.pending_advance.hash(&mut h);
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

            let theme = game.active_theme();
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
                game.active_theme(),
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

const EMBEDDED_NAPOLEONIC_PREVIEW: &[u8] = include_bytes!("../../campaigns/napoleonic/preview.jpg");

/// Map-table background of the menu (`ui::menu::pal::TABLE`), used to blend artwork into the UI.
/// The illustration card sits on a raised sheet (`pal::SHEET`), so its bottom fades into that tone.
const MENU_TABLE: [u8; 3] = [0x23, 0x2D, 0x29];
/// Panel rule colour of the menu (`ui::menu::pal::RULE`).
const MENU_RULE: [u8; 4] = [0x3A, 0x4A, 0x43, 255];

/// Darkens the image toward its edges (soft oval vignette) and fades the bottom `fade` fraction
/// into the menu's table colour, so illustrations sit inside the UI instead of on top of it.
fn grade_into_menu(img: &mut RgbaImage, vignette: f32, fade: f32) {
    let (w, h) = (img.width() as f32, img.height() as f32);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let nx = (x as f32 + 0.5) / w * 2.0 - 1.0;
        let ny = (y as f32 + 0.5) / h * 2.0 - 1.0;
        let d = (nx * nx * 0.55 + ny * ny * 0.45).sqrt();
        let v = 1.0 - vignette * ((d - 0.55) / 0.6).clamp(0.0, 1.0).powf(1.6);
        let fy = (y as f32 + 0.5) / h;
        let f = if fade > 0.0 { ((fy - (1.0 - fade)) / fade).clamp(0.0, 1.0).powf(1.4) } else { 0.0 };
        for c in 0..3 {
            let lit = p[c] as f32 * v;
            p[c] = (lit * (1.0 - f) + MENU_TABLE[c] as f32 * f).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Renders the Main Menu title banner (hand-built pixel art, see `art::render_banner`).
fn render_title_banner(w: u32, h: u32) -> RgbaImage {
    art::render_banner(w, h)
}

/// Decodes a campaign's illustration (`campaigns/<id>/preview.jpg|png`) once and keeps a
/// 640 px-wide working copy in memory, so redraws never re-decode the multi-megabyte JPEG.
fn campaign_illustration(campaign_id: &str) -> Option<RgbaImage> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, Option<RgbaImage>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().ok()?;
    map.entry(campaign_id.to_string())
        .or_insert_with(|| {
            let jpg_path = format!("campaigns/{}/preview.jpg", campaign_id);
            let png_path = format!("campaigns/{}/preview.png", campaign_id);
            image::open(&jpg_path)
                .or_else(|_| image::open(&png_path))
                .or_else(|e| {
                    if campaign_id == "napoleonic" {
                        image::load_from_memory(EMBEDDED_NAPOLEONIC_PREVIEW)
                    } else {
                        Err(e)
                    }
                })
                .ok()
                .map(|img| {
                    let w = img.width().min(640);
                    let h = (img.height() as u64 * w as u64 / img.width().max(1) as u64) as u32;
                    img.resize_exact(w, h.max(1), image::imageops::FilterType::Lanczos3).to_rgba8()
                })
        })
        .clone()
}

/// Decodes and caches a campaign's illustration ahead of time (called from the startup splash thread).
pub fn warm_illustration(campaign_id: &str) {
    let _ = campaign_illustration(campaign_id);
}

/// Campaign illustration scaled to exactly `w × h` (cover-cropped), for the half-block text-mode preview.
pub fn campaign_illustration_thumb(campaign_id: &str, w: u32, h: u32) -> Option<RgbaImage> {
    let src = campaign_illustration(campaign_id)?;
    let mut img = DynamicImage::ImageRgba8(src)
        .resize_to_fill(w.max(1), h.max(1), image::imageops::FilterType::Triangle)
        .to_rgba8();
    grade_into_menu(&mut img, 0.45, 0.22);
    Some(img)
}

/// Renders the campaign illustration card for the Main Menu details panel: cover-fitted,
/// softly vignetted, with the bottom edge fading into the panel and a thin rule frame.
/// Loads `campaigns/<id>/preview.jpg` (or `.png`) when present.
fn render_campaign_card(w: u32, h: u32, campaign_id: &str, _era: &str) -> RgbaImage {
    if let Some(src) = campaign_illustration(campaign_id) {
        let mut rgba = DynamicImage::ImageRgba8(src)
            .resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        grade_into_menu(&mut rgba, 0.45, 0.22);
        let wi = w as i32;
        let hi = h as i32;
        fill_rect(&mut rgba, 0, 0, wi, 1, MENU_RULE);
        fill_rect(&mut rgba, 0, 0, 1, hi, MENU_RULE);
        fill_rect(&mut rgba, wi - 1, 0, 1, hi, MENU_RULE);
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


#[cfg(test)]
mod tests {
    use super::*;
    use super::sprites::draw_unit_sprite;
    use crate::data::SpriteKind;

    /// Saves campaign cards at typical terminal sizes for visual review:
    /// `BLITZ_PREVIEW_DIR=/tmp/x cargo test menu_art_preview -- --ignored`
    /// (the banner itself: `art_preview`).
    #[test]
    #[ignore]
    fn menu_art_preview() {
        let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
        // 200×11 and 120×9 terminal cells at an 8×16 px font.
        for id in ["napoleonic", "clone_wars", "solar_expanse"] {
            render_campaign_card(496, 272, id, "").save(format!("{}/card_{}.png", dir, id)).unwrap();
        }
    }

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
            SpriteKind::SciFiTrooper,
            SpriteKind::ArmoredTrooper,
            SpriteKind::EnergyBlade,
            SpriteKind::SpeederBike,
            SpriteKind::HoverTank,
            SpriteKind::LightWalker,
            SpriteKind::HeavyWalker,
            SpriteKind::IonCannon,
            SpriteKind::HoverTransport,
            SpriteKind::StarFighterX,
            SpriteKind::StarBomber,
            SpriteKind::TwinPodFighter,
            SpriteKind::AssaultShuttle,
            SpriteKind::BlockadeRunner,
            SpriteKind::OrganicCruiser,
            SpriteKind::WedgeDestroyer,
            SpriteKind::BattleStation,
            SpriteKind::BattleDroid,
            SpriteKind::HeavyDroid,
            SpriteKind::DroidTankAAT,
            SpriteKind::DroidFighter,
            SpriteKind::RingBattleship,
            SpriteKind::SixLegWalker,
            SpriteKind::GunshipLAAT,
            SpriteKind::DeltaFighter,
            SpriteKind::TwinBridgeCruiser,
        ];
        // Render crisp preview sheet of all 64 unit subtype icons on blue & red counters
        let mut sheet = RgbaImage::from_pixel(720, 1280, Rgba([22, 28, 42, 255]));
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

