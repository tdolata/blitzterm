//! Graphics-mode battle board engine with interchangeable visual sets ("zestawy").
//!
//! The engine owns everything that is the same for every set — hex geometry, the per-hex tile
//! cache, ragged colour transitions between neighbouring terrains, fog, pencil highlights, the
//! cursor and where counters and objective markers go. A set (`Style`) only paints: the ground of
//! one hex (base, variants, linear features, symbols, edge details), a counter and an objective
//! marker. Adding a set means adding one module and one `TileSet` variant.

mod prim;
mod realistic;
mod staff;
mod storybook;

use super::hex_center_px;
use crate::app::App;
use crate::data::{ArtEra, CampaignTheme, TerrainType};
use crate::game::{GameState, Side, Unit};
use crate::hex::Hex;
use image::{Rgba, RgbaImage};
use prim::*;
use std::collections::HashMap;

/// Visual set of the graphics-mode board, switchable with `v` or `--zestaw=…`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileSet {
    /// Printed staff map with cardboard NATO-symbol counters.
    Staff,
    /// Storybook map for children with illustrated characters on round tokens.
    Storybook,
    /// Aerial-photo terrain with painted miniatures on round bases.
    Realistic,
}

impl TileSet {
    pub const ALL: [TileSet; 3] = [TileSet::Staff, TileSet::Storybook, TileSet::Realistic];

    /// Identifier used on the command line and in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            TileSet::Staff => "sztabowy",
            TileSet::Storybook => "bajkowy",
            TileSet::Realistic => "realistyczny",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TileSet::Staff => "Sztabowy",
            TileSet::Storybook => "Bajkowy",
            TileSet::Realistic => "Realistyczny",
        }
    }

    pub fn from_id(s: &str) -> Option<TileSet> {
        match s.to_lowercase().as_str() {
            "sztabowy" | "staff" => Some(TileSet::Staff),
            "bajkowy" | "storybook" | "kids" => Some(TileSet::Storybook),
            "realistyczny" | "realistic" => Some(TileSet::Realistic),
            _ => None,
        }
    }

    pub fn next(self) -> TileSet {
        let i = TileSet::ALL.iter().position(|&t| t == self).unwrap_or(0);
        TileSet::ALL[(i + 1) % TileSet::ALL.len()]
    }

    fn style(self) -> &'static dyn Style {
        match self {
            TileSet::Staff => &staff::Staff,
            TileSet::Storybook => &storybook::Storybook,
            TileSet::Realistic => &realistic::Realistic,
        }
    }
}

/// Everything a set needs to paint one hex of ground.
pub(super) struct HexEnv {
    pub hex: Hex,
    pub terrain: TerrainType,
    pub theme: CampaignTheme,
    pub era: ArtEra,
    /// Deterministic per-hex variant (0..4) so neighbouring hexes of one terrain look different.
    pub variant: u32,
    /// Explored neighbours in `Hex::neighbors` order (0 = NE, 1 = SE, 2 = S, 3 = SW, 4 = NW, 5 = N).
    pub nbs: [Option<TerrainType>; 6],
}

/// Highlight colours of a set.
pub(super) struct Pencils {
    pub blue: C,
    pub red: C,
    pub brass: C,
    pub paper: C,
}

#[allow(clippy::too_many_arguments)]
pub(super) trait Style: Sync {
    /// Board background (beyond the map edge).
    fn table(&self) -> C;
    /// Base tone of a terrain, used for the ragged transitions into neighbouring hexes.
    fn base_of(&self, t: TerrainType, theme: CampaignTheme) -> C;
    /// Paints the complete ground of one hex centred at (cx, cy) — the engine has already laid the
    /// base tone and the transitions; the set adds linear features, symbols and edge details.
    fn paint_ground(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, env: &HexEnv);
    fn paint_unknown(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32);
    /// Wash over explored hexes that are out of sight.
    fn fog(&self) -> (C, f32);
    /// Hairline grid between hexes.
    fn grid(&self) -> (C, f32);
    fn pencils(&self) -> Pencils;
    fn draw_counter(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, unit: &Unit, game: &GameState, other_layer: bool);
    fn draw_objective(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, owner: Option<Side>, victory: bool, deploy: bool);
}

// ------------------------------------------------------------------ tile cache

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct TileKey {
    set: TileSet,
    terrain: u8,
    theme: u8,
    era: u8,
    variant: u8,
    nbs: [u8; 6],
    r_bits: u32,
    /// Hex position matters for scattered details; keep it so two equal-looking keys never collide.
    hex: (i32, i32),
}

/// Rendered hex grounds, keyed by everything that affects their look.
#[derive(Default)]
pub struct TileCache {
    tiles: HashMap<TileKey, RgbaImage>,
}

impl TileCache {
    fn get_or_paint(&mut self, key: TileKey, paint: impl FnOnce() -> RgbaImage) -> &RgbaImage {
        if self.tiles.len() > 6000 {
            self.tiles.clear();
        }
        self.tiles.entry(key).or_insert_with(paint)
    }
}

fn terrain_code(t: TerrainType) -> u8 {
    use TerrainType::*;
    match t {
        Clear => 0,
        Forest => 1,
        Hill => 2,
        Mountain => 3,
        Town => 4,
        City => 5,
        Fort => 6,
        River => 7,
        Bridge => 8,
        Swamp => 9,
        Road => 10,
        Water => 11,
        Airfield => 12,
    }
}

fn is_water_like(t: TerrainType) -> bool {
    matches!(t, TerrainType::River | TerrainType::Water | TerrainType::Bridge)
}

/// Ragged colour transition along every edge facing a different terrain: within a noisy band both
/// hexes drift halfway toward each other's base tone, so they meet seamlessly on the shared edge
/// while each hex centre keeps an unmistakable look. Water edges are left to the set's shoreline.
fn blend_edges(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, env: &HexEnv, style: &dyn Style) {
    let h = r * 0.866_025_4;
    let band = r * 0.32;
    for_hex_pixels(cx, cy, r + 0.6, |x, y, dx, dy| {
        // Nearest edge: edges have outward normals at 30° + 60°·e.
        let mut best = (f32::MAX, 0usize);
        for e in 0..6 {
            let a = (30.0 + 60.0 * e as f32).to_radians();
            let d = h - (dx * a.cos() + dy * a.sin());
            if d < best.0 {
                best = (d, e);
            }
        }
        let dir = DIR_EDGE.iter().position(|&e| e == best.1).unwrap_or(0);
        let Some(nt) = env.nbs[dir] else { return };
        if nt == env.terrain || is_water_like(nt) || env.terrain == TerrainType::Water {
            return;
        }
        let noise = h01(x / 2, y / 2, 4242) * 0.6 + h01(x / 5, y / 5, 99) * 0.6;
        let reach = band * (0.45 + noise);
        if best.0 < reach {
            let t = (1.0 - best.0 / reach).clamp(0.0, 1.0);
            blend(img, x, y, style.base_of(nt, env.theme), 0.5 * t * t.sqrt());
        }
    });
}

fn paint_tile(style: &dyn Style, r: f32, env: &HexEnv) -> RgbaImage {
    let size = (2.0 * r).ceil() as u32 + 6;
    let c = (size / 2) as i32;
    let base = style.base_of(env.terrain, env.theme);
    let mut tile = RgbaImage::from_pixel(size, size, Rgba([base[0], base[1], base[2], 255]));
    // Print grain so large flat areas never look like plastic.
    for_hex_pixels(c, c, r + 0.6, |x, y, _, _| {
        let n = h01(x + env.hex.col * 977, y + env.hex.row * 613, 1);
        if n > 0.88 {
            blend(&mut tile, x, y, shade(base, 1.08), 1.0);
        } else if n < 0.1 {
            blend(&mut tile, x, y, shade(base, 0.92), 1.0);
        }
    });
    blend_edges(&mut tile, c, c, r, env, style);
    style.paint_ground(&mut tile, c, c, r, env);
    tile
}

fn blit_hex(img: &mut RgbaImage, tile: &RgbaImage, cx: i32, cy: i32, r: f32) {
    let c = (tile.width() / 2) as i32;
    let (w, h) = (img.width() as i32, img.height() as i32);
    for_hex_pixels(cx, cy, r + 0.6, |x, y, _, _| {
        if x < 0 || y < 0 || x >= w || y >= h {
            return;
        }
        let (tx, ty) = (x - cx + c, y - cy + c);
        if tx >= 0 && ty >= 0 && (tx as u32) < tile.width() && (ty as u32) < tile.height() {
            img.put_pixel(x as u32, y as u32, *tile.get_pixel(tx as u32, ty as u32));
        }
    });
}

// ------------------------------------------------------------------ board

/// Renders the visible part of the battle board into a `w × h` image with the given set.
#[allow(clippy::too_many_arguments)]
pub fn render_board(
    img_w: u32,
    img_h: u32,
    app: &App,
    game: &GameState,
    r: f32,
    dx: i32,
    dy: i32,
    set: TileSet,
    cache: &mut TileCache,
) -> RgbaImage {
    let style = set.style();
    let table = style.table();
    let mut img = RgbaImage::from_pixel(img_w, img_h, Rgba([table[0], table[1], table[2], 255]));
    let zoom = app.gfx_zoom();
    let theme = game.active_theme();
    let era = game.campaign.meta.art_era_for(&game.scenario);
    let vis_cols = ((img_w as i32) / dx.max(1) + 3).min(game.width as i32);
    let vis_rows = ((img_h as i32) / dy.max(1) + 3).min(game.height as i32);

    let mut cells: Vec<(Hex, i32, i32)> = Vec::new();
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
            let (cx, cy) = hex_center_px(c_off, r_off, col, zoom);
            cells.push((Hex::new(col, row), cx, cy));
        }
    }

    // 1. Ground tiles (cached), unknown ground, fog.
    for &(hex, cx, cy) in &cells {
        if !game.is_explored_by_player(hex) {
            style.paint_unknown(&mut img, cx, cy, r);
            continue;
        }
        let terrain = game.terrain_at(hex);
        let nb = hex.neighbors();
        let mut nbs = [None; 6];
        for d in 0..6 {
            if game.in_bounds(nb[d]) && game.is_explored_by_player(nb[d]) {
                nbs[d] = Some(game.terrain_at(nb[d]));
            }
        }
        let env = HexEnv { hex, terrain, theme, era, variant: hash(hex.col, hex.row, 7) % 4, nbs };
        let key = TileKey {
            set,
            terrain: terrain_code(terrain),
            theme: theme as u8,
            era: era as u8,
            variant: env.variant as u8,
            nbs: nbs.map(|n| n.map(terrain_code).unwrap_or(255)),
            r_bits: r.to_bits(),
            hex: (hex.col, hex.row),
        };
        let tile = cache.get_or_paint(key, || paint_tile(style, r, &env));
        blit_hex(&mut img, tile, cx, cy, r);
        if !game.is_visible_to_player(hex) {
            let (c, a) = style.fog();
            wash_hex(&mut img, cx, cy, r + 0.6, c, a);
        }
    }
    let (grid_c, grid_a) = style.grid();
    for &(_, cx, cy) in &cells {
        hex_outline(&mut img, cx, cy, r, 1.0, grid_c, grid_a, 1.0);
    }

    // 2. Pencil highlights.
    let p = style.pencils();
    let bw = (r / 11.0).clamp(2.0, 5.0);
    for &(hex, cx, cy) in &cells {
        if game.deployment_phase && game.deployment_hexes.contains(&hex) {
            wash_hex(&mut img, cx, cy, r - 1.0, p.blue, 0.16);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw * 0.6, p.blue, 0.7, 0.32);
        }
        if app.transport_reachable.contains_key(&hex) {
            wash_hex(&mut img, cx, cy, r - 1.0, p.brass, 0.2);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw * 0.7, p.brass, 0.75, 1.0);
        }
        if app.reachable.contains_key(&hex) {
            wash_hex(&mut img, cx, cy, r - 1.0, p.blue, 0.22);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw * 0.7, p.blue, 0.8, 1.0);
        }
        if app.attackable_hexes.contains(&hex) {
            wash_hex(&mut img, cx, cy, r - 1.0, p.red, 0.3);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw, p.red, 1.0, 1.0);
        }
        if app.ai_highlight_target == Some(hex) {
            let c = if app.ai_highlight_is_attack { p.red } else { p.brass };
            wash_hex(&mut img, cx, cy, r - 1.0, c, 0.3);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw, c, 1.0, 1.0);
        }
        if app.ai_highlight_actor == Some(hex) {
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw, p.brass, 1.0, 1.0);
        }
    }

    // 3. Objectives, selection and counters.
    for &(hex, cx, cy) in &cells {
        if !game.is_explored_by_player(hex) {
            continue;
        }
        if let Some(obj) = game.objectives.get(&hex) {
            style.draw_objective(&mut img, cx, cy, r, obj.owner, obj.is_victory_hex, obj.is_deploy_hex);
        }
    }
    let selected_pos = app.selected_unit_id.and_then(|id| game.unit_by_id(id)).map(|u| u.pos);
    for &(hex, cx, cy) in &cells {
        if selected_pos == Some(hex) {
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw, p.paper, 1.0, 1.0);
        }
        let visible = game.is_visible_to_player(hex);
        if let Some(unit) = game.unit_at_layer(hex, app.air_layer).filter(|u| u.side == Side::Player || visible) {
            let other = game
                .unit_at_exact_layer(hex, !game.unit_is_air(unit))
                .filter(|u| u.side == Side::Player || visible)
                .is_some();
            style.draw_counter(&mut img, cx, cy, r, unit, game, other);
        }
    }

    // 4. Cursor: corner brackets (never confused with the full selection outline).
    if let Some(cur) = app.gfx_cursor.filter(|_| !app.is_ai_animating()) {
        if let Some(&(_, cx, cy)) = cells.iter().find(|(h, _, _)| *h == cur) {
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw + 1.0, p.paper, 1.0, 0.3);
        }
    }
    img
}

#[cfg(test)]
mod tests;
