mod art;
mod board;

pub use board::{TileCache, TileSet};

pub use art::render_emblem;
mod paint;

use paint::fill_rect;

use crate::app::App;
use crate::game::{GameState, Side};
use crate::hex::Hex;
use image::{DynamicImage, Rgba, RgbaImage};
use ratatui::layout::Rect;
use ratatui_image::picker::{Capability, Picker, ProtocolType};
use ratatui_image::protocol::StatefulProtocol;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// Base flat-top odd-q hex pixel dimensions (at zoom = 1.0).
/// Hex radius at zoom 1.0 — large enough for illustrated characters on counters.
pub const BASE_HEX_R: f32 = 48.0;
pub const BASE_HEX_DX: f32 = 72.0;
pub const BASE_HEX_DY: f32 = 83.0;
pub const MARGIN_X: i32 = 54;
pub const MARGIN_Y: i32 = 48;

pub const ZOOM_LEVELS: [f32; 5] = [0.55, 0.7, 0.85, 1.0, 1.25];
pub const DEFAULT_ZOOM_IDX: usize = 3;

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
    /// Painted hex grounds of the battle board (per set, terrain, neighbours, variant and zoom).
    tiles: TileCache,
}

impl GfxRenderer {
    pub fn init(arg: GraphicsArg) -> Self {
        let mut picker =
            Picker::from_query_stdio().unwrap_or_else(|_| Picker::from_fontsize((8, 16)));
        // The Kitty protocol is drawn with Unicode placeholders, which only kitty itself and its
        // close followers support. Terminals that answer the Kitty query *and* also report Sixel
        // (WezTerm, Konsole) show the placeholders as empty boxes, so give them Sixel instead.
        // Kitty and Ghostty do not report Sixel and keep their native protocol.
        if picker.protocol_type() == ProtocolType::Kitty
            && picker.capabilities().contains(&Capability::Sixel)
        {
            picker.set_protocol_type(ProtocolType::Sixel);
        }
        // WezTerm draws iTerm2 images much faster than Sixel. Over SSH its environment variables
        // do not reach us, so ask the terminal for its name (XTVERSION).
        if matches!(picker.protocol_type(), ProtocolType::Sixel | ProtocolType::Kitty)
            && terminal_name().is_some_and(|n| n.contains("WezTerm"))
        {
            picker.set_protocol_type(ProtocolType::Iterm2);
        }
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
            tiles: TileCache::default(),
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

        let img = render_pixel_map(img_w, img_h, app, game, &mut self.tiles);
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
    app.tileset.hash(&mut h);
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

fn render_pixel_map(img_w: u32, img_h: u32, app: &App, game: &GameState, tiles: &mut TileCache) -> RgbaImage {
    let zoom = app.gfx_zoom();
    let hex_r = BASE_HEX_R * zoom;
    let dx = (BASE_HEX_DX * zoom).round() as i32;
    let dy = (BASE_HEX_DY * zoom).round() as i32;
    board::render_board(img_w, img_h, app, game, hex_r, dx, dy, app.tileset, tiles)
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


/// Asks the terminal for its name and version (XTVERSION, `CSI > q`), followed by a primary
/// device-attributes query that every terminal answers, so we never wait for a reply that will
/// not come. Returns the reported name, e.g. `WezTerm 20240203-110809-5046fc22`.
#[cfg(unix)]
fn terminal_name() -> Option<String> {
    use std::io::{IsTerminal, Write};
    use std::time::{Duration, Instant};
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return None;
    }
    crossterm::terminal::enable_raw_mode().ok()?;
    let mut reply = Vec::new();
    let sent = {
        let mut out = std::io::stdout();
        out.write_all(b"\x1b[>q\x1b[c").and_then(|_| out.flush()).is_ok()
    };
    if sent {
        let deadline = Instant::now() + Duration::from_millis(400);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            let mut fds = libc::pollfd { fd: libc::STDIN_FILENO, events: libc::POLLIN, revents: 0 };
            // SAFETY: one valid pollfd for stdin, which stays open for the whole program.
            let ready = unsafe { libc::poll(&mut fds, 1, left.as_millis() as libc::c_int) };
            if ready <= 0 {
                break;
            }
            let mut buf = [0u8; 256];
            // SAFETY: reads at most buf.len() bytes into a live stack buffer.
            let n = unsafe { libc::read(libc::STDIN_FILENO, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            reply.extend_from_slice(&buf[..n as usize]);
            // The device-attributes answer (`CSI ? … c`) comes last: stop once it has arrived.
            if let Some(i) = reply.windows(3).position(|w| w == b"\x1b[?") {
                if reply[i..].contains(&b'c') {
                    break;
                }
            }
        }
    }
    let _ = crossterm::terminal::disable_raw_mode();
    // XTVERSION answer: DCS > | name ST
    let text = String::from_utf8_lossy(&reply);
    let start = text.find("\x1bP>|")? + 4;
    let end = text[start..].find('\x1b').map(|e| start + e).unwrap_or(text.len());
    Some(text[start..end].to_string())
}

#[cfg(not(unix))]
fn terminal_name() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_menu_assets_render() {
        let banner = render_title_banner(640, 160);
        assert_eq!(banner.dimensions(), (640, 160));
        let card = render_campaign_card(480, 220, "napoleonic", "Napoleonic");
        assert_eq!(card.dimensions(), (480, 220));
    }

}
