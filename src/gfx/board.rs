//! Graphics-mode battle board, designed from scratch in the board-wargame idiom:
//! printed staff-map terrain (distinguished by value *and* pattern, not hue alone) and
//! thick cardboard counters carrying a tactical class symbol in a frame, a type code,
//! strength, veteran stars and action pips. Everything is epoch-neutral: the same symbol
//! language reads for legions, armoured divisions and star fleets.

use super::hex_center_px;
use crate::app::App;
use crate::data::{CampaignTheme, TerrainType, UnitClass, UnitType};
use crate::game::{GameState, Side, Unit};
use crate::hex::Hex;
use image::{Rgba, RgbaImage};

type C = [u8; 3];

// Staff-table palette (see `ui::menu::pal`).
const TABLE: C = [0x17, 0x20, 0x1D];
const PAPER: C = [0xE6, 0xDF, 0xCB];
const BLUE: C = [0x79, 0xA6, 0xCF];
const RED: C = [0xCC, 0x6B, 0x5E];
const BRASS: C = [0xC9, 0xA6, 0x4E];
const INK: C = [0x0E, 0x13, 0x10];

// ------------------------------------------------------------------ primitives

fn mix(a: C, b: C, t: f32) -> C {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

fn shade(c: C, f: f32) -> C {
    let m = |v: u8| (v as f32 * f).round().clamp(0.0, 255.0) as u8;
    [m(c[0]), m(c[1]), m(c[2])]
}

fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn h01(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) & 0xFFFF) as f32 / 65_536.0
}

fn blend(img: &mut RgbaImage, x: i32, y: i32, c: C, a: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let p = img.get_pixel_mut(x as u32, y as u32);
    let a = a.clamp(0.0, 1.0);
    for i in 0..3 {
        p[i] = (p[i] as f32 * (1.0 - a) + c[i] as f32 * a).round() as u8;
    }
}

fn put(img: &mut RgbaImage, x: i32, y: i32, c: C) {
    blend(img, x, y, c, 1.0);
}

fn rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, c: C, a: f32) {
    for yy in y..y + h {
        for xx in x..x + w {
            blend(img, xx, yy, c, a);
        }
    }
}

fn disc(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, c: C, a: f32) {
    let r2 = r * r;
    for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
        for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if dx * dx + dy * dy <= r2 {
                blend(img, x, y, c, a);
            }
        }
    }
}

fn ellipse(img: &mut RgbaImage, cx: f32, cy: f32, rx: f32, ry: f32, c: C, a: f32) {
    for y in (cy - ry).floor() as i32..=(cy + ry).ceil() as i32 {
        for x in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
            let (dx, dy) = ((x as f32 + 0.5 - cx) / rx.max(0.5), (y as f32 + 0.5 - cy) / ry.max(0.5));
            if dx * dx + dy * dy <= 1.0 {
                blend(img, x, y, c, a);
            }
        }
    }
}

fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy) = (bx - ax, by - ay);
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0 { (((px - ax) * vx + (py - ay) * vy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (qx, qy) = (ax + vx * t, ay + vy * t);
    ((px - qx).powi(2) + (py - qy).powi(2)).sqrt()
}

/// Round-capped stroke of width `w`, blended once per pixel (no alpha build-up).
fn stroke(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), w: f32, c: C, alpha: f32) {
    let half = (w / 2.0).max(0.5);
    let (x0, x1) = ((a.0.min(b.0) - half).floor() as i32, (a.0.max(b.0) + half).ceil() as i32);
    let (y0, y1) = ((a.1.min(b.1) - half).floor() as i32, (a.1.max(b.1) + half).ceil() as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            if seg_dist(x as f32 + 0.5, y as f32 + 0.5, a.0, a.1, b.0, b.1) <= half {
                blend(img, x, y, c, alpha);
            }
        }
    }
}

fn inside_hex(dx: f32, dy: f32, r: f32) -> bool {
    let (ax, ay) = (dx.abs(), dy.abs());
    let h = r * 0.866_025_4;
    ay <= h && ax <= r && 0.866_025_4 * ax + 0.5 * ay <= h
}

fn for_hex_pixels(cx: i32, cy: i32, r: f32, mut f: impl FnMut(i32, i32, f32, f32)) {
    let rr = r.ceil() as i32 + 1;
    for y in cy - rr..=cy + rr {
        for x in cx - rr..=cx + rr {
            let (dx, dy) = (x as f32 + 0.5 - cx as f32, y as f32 + 0.5 - cy as f32);
            if inside_hex(dx, dy, r) {
                f(x, y, dx, dy);
            }
        }
    }
}

fn wash_hex(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, c: C, a: f32) {
    for_hex_pixels(cx, cy, r, |x, y, _, _| blend(img, x, y, c, a));
}

/// Vertex `i` of a flat-top hex (angle 60·i°).
fn vertex(cx: f32, cy: f32, r: f32, i: usize) -> (f32, f32) {
    let a = (i as f32) * std::f32::consts::FRAC_PI_3;
    (cx + r * a.cos(), cy + r * a.sin())
}

/// Edge index (between vertex e and e+1) for a neighbour direction as ordered by `Hex::neighbors`
/// (0 = NE, 1 = SE, 2 = S, 3 = SW, 4 = NW, 5 = N).
const DIR_EDGE: [usize; 6] = [5, 0, 1, 2, 3, 4];

fn edge_mid(cx: f32, cy: f32, r: f32, dir: usize) -> (f32, f32) {
    let e = DIR_EDGE[dir];
    let (a, b) = (vertex(cx, cy, r, e), vertex(cx, cy, r, (e + 1) % 6));
    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
}

#[allow(clippy::too_many_arguments)]
/// Hex outline; `frac` < 1 draws only the corner portions of each edge (bracket style).
fn hex_outline(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, w: f32, c: C, a: f32, frac: f32) {
    let (fx, fy) = (cx as f32, cy as f32);
    for i in 0..6 {
        let p = vertex(fx, fy, r, i);
        let q = vertex(fx, fy, r, (i + 1) % 6);
        if frac >= 1.0 {
            stroke(img, p, q, w, c, a);
        } else {
            let lerp = |t: f32| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
            stroke(img, p, lerp(frac), w, c, a);
            stroke(img, lerp(1.0 - frac), q, w, c, a);
        }
    }
}

// ------------------------------------------------------------------ terrain looks

/// Base, dark and light tones for a terrain in a theme. Values (not just hues) are spread so
/// every terrain reads apart even on a dim terminal.
struct Look {
    base: C,
    dark: C,
    light: C,
}

fn look(t: TerrainType, theme: CampaignTheme) -> Look {
    use TerrainType::*;
    let l = |b: u32, d: u32, li: u32| {
        let hx = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8];
        Look { base: hx(b), dark: hx(d), light: hx(li) }
    };
    match theme {
        CampaignTheme::Space => match t {
            Clear | Road => l(0x151B27, 0x0F141D, 0x8A93A6),
            Forest => l(0x1C222E, 0x3E3B38, 0x8A847A),
            Hill => l(0x1B1C2B, 0x3A3052, 0x6E5A8E),
            Mountain => l(0x181D28, 0x3A3732, 0x9A9488),
            Town | City | Fort | Airfield => l(0x18202E, 0x4A5566, 0xC8D2DE),
            River | Bridge => l(0x181C29, 0x7E4440, 0xB0625A),
            Swamp => l(0x172430, 0x2E5E64, 0x5E9EA4),
            Water => l(0x0B0E15, 0x080A10, 0x262C3A),
        },
        CampaignTheme::Desert => match t {
            Clear | Road | River | Bridge => l(0xA48C60, 0x8A744E, 0xBBA477),
            Forest => l(0x9C8A5E, 0x4E6A38, 0x6E8E4C),
            Hill => l(0xAE9666, 0x86704C, 0xC6B082),
            Mountain => l(0x8A6A50, 0x5E4636, 0xB08A66),
            Town | City => l(0x9E8862, 0x6E5A40, 0xC9B68C),
            Fort => l(0x9A8460, 0x5E4E38, 0xC2AE84),
            Swamp => l(0x8C8870, 0x6A6A56, 0xD6D0BA),
            Water => l(0x3A5C74, 0x2C485E, 0x6E92AC),
            Airfield => l(0x968460, 0x6A6048, 0xC4BCA6),
        },
        CampaignTheme::Land => match t {
            Clear | Road | River | Bridge => l(0x5B6A48, 0x4A583A, 0x72815A),
            Forest => l(0x3C5434, 0x22341E, 0x5C7A4A),
            Hill => l(0x77694A, 0x564A32, 0x91835E),
            Mountain => l(0x6A6760, 0x45433E, 0xCFC9BA),
            Town => l(0x606C4C, 0x84503F, 0xC8B898),
            City => l(0x6A6457, 0x48423A, 0xB9AA8E),
            Fort => l(0x5E694A, 0x3C3832, 0xA9A291),
            Swamp => l(0x4D5B48, 0x2C3A2C, 0x4C6A72),
            Water => l(0x3C5D77, 0x2E4960, 0x7096B0),
            Airfield => l(0x666B5A, 0x4C4E46, 0xC6C4B6),
        },
    }
}

fn water_tones(theme: CampaignTheme) -> (C, C, C) {
    match theme {
        // (bank, water, ripple)
        CampaignTheme::Space => ([0x2A, 0x16, 0x18], [0x5E, 0x2E, 0x2E], [0xB0, 0x62, 0x5A]),
        CampaignTheme::Desert => ([0x6E, 0x5E, 0x40], [0x47, 0x74, 0x92], [0x86, 0xA8, 0xC0]),
        CampaignTheme::Land => ([0x34, 0x48, 0x40], [0x4A, 0x76, 0x94], [0x82, 0xA6, 0xC0]),
    }
}

fn road_tones(theme: CampaignTheme) -> (C, C) {
    match theme {
        CampaignTheme::Space => ([0x22, 0x30, 0x44], [0x5E, 0x82, 0xAA]),
        CampaignTheme::Desert => ([0x7A, 0x66, 0x46], [0xC8, 0xB4, 0x8A]),
        CampaignTheme::Land => ([0x5E, 0x52, 0x3C], [0xA4, 0x92, 0x6C]),
    }
}

fn is_water_like(t: TerrainType) -> bool {
    matches!(t, TerrainType::River | TerrainType::Water | TerrainType::Bridge)
}

fn is_road_like(t: TerrainType) -> bool {
    matches!(
        t,
        TerrainType::Road | TerrainType::Bridge | TerrainType::Town | TerrainType::City | TerrainType::Fort | TerrainType::Airfield
    )
}

// ------------------------------------------------------------------ terrain drawing

fn fill_base(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, lk: &Look, seed: u32) {
    // A whisper of print grain so large flat areas don't look like plastic.
    for_hex_pixels(cx, cy, r + 0.6, |x, y, _, _| {
        let n = h01(x, y, seed);
        let c = if n > 0.86 { mix(lk.base, lk.light, 0.12) } else if n < 0.12 { mix(lk.base, lk.dark, 0.14) } else { lk.base };
        put(img, x, y, c);
    });
}

/// Rivers (and space minefields) as continuous ribbons from the hex centre to every connected edge.
fn draw_river(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, links: &[usize], theme: CampaignTheme) {
    let (bank, water, ripple) = water_tones(theme);
    let ends: Vec<(f32, f32)> = if links.is_empty() {
        vec![edge_mid(cx, cy, r, 3), edge_mid(cx, cy, r, 0)]
    } else {
        links.iter().map(|&d| edge_mid(cx, cy, r * 1.04, d)).collect()
    };
    if theme == CampaignTheme::Space {
        // Mine belt: faint band with mines strung along it.
        for e in &ends {
            stroke(img, (cx, cy), *e, r * 0.34, water, 0.45);
        }
        for e in &ends {
            for k in 0..3 {
                let t = 0.2 + k as f32 * 0.33;
                let (mx, my) = (cx + (e.0 - cx) * t, cy + (e.1 - cy) * t);
                disc(img, mx, my, r * 0.07, ripple, 1.0);
                disc(img, mx, my, r * 0.03, PAPER, 0.8);
            }
        }
        return;
    }
    for e in &ends {
        stroke(img, (cx, cy), *e, r * 0.46, bank, 1.0);
    }
    for e in &ends {
        stroke(img, (cx, cy), *e, r * 0.32, water, 1.0);
    }
    for e in &ends {
        let mid = (cx + (e.0 - cx) * 0.55, cy + (e.1 - cy) * 0.55);
        stroke(img, (cx + (e.0 - cx) * 0.15, cy + (e.1 - cy) * 0.15), mid, (r * 0.05).max(1.0), ripple, 0.7);
    }
}

fn draw_roads(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, links: &[usize], theme: CampaignTheme, hub: bool) {
    if links.is_empty() {
        return;
    }
    let (edge, fill) = road_tones(theme);
    let ends: Vec<(f32, f32)> = links.iter().map(|&d| edge_mid(cx, cy, r * 1.04, d)).collect();
    // Towns / cities only get the stubs leading in; the road itself stops at the built-up area.
    let start = |e: (f32, f32)| if hub { (cx + (e.0 - cx) * 0.45, cy + (e.1 - cy) * 0.45) } else { (cx, cy) };
    if theme == CampaignTheme::Space {
        for e in &ends {
            let s = start(*e);
            for k in 0..4 {
                let t0 = k as f32 / 4.0;
                let t1 = t0 + 0.14;
                let p = (s.0 + (e.0 - s.0) * t0, s.1 + (e.1 - s.1) * t0);
                let q = (s.0 + (e.0 - s.0) * t1, s.1 + (e.1 - s.1) * t1);
                stroke(img, p, q, (r * 0.07).max(1.5), fill, 0.85);
            }
        }
        return;
    }
    for e in &ends {
        stroke(img, start(*e), *e, r * 0.2, edge, 1.0);
    }
    for e in &ends {
        stroke(img, start(*e), *e, r * 0.12, fill, 1.0);
    }
}

fn tree(img: &mut RgbaImage, x: f32, y: f32, s: f32, lk: &Look) {
    disc(img, x + s * 0.28, y + s * 0.34, s, INK, 0.35); // shadow on the ground
    disc(img, x, y, s, lk.dark, 1.0);
    disc(img, x - s * 0.12, y - s * 0.12, s * 0.78, mix(lk.dark, lk.light, 0.55), 1.0);
    disc(img, x - s * 0.32, y - s * 0.34, s * 0.34, lk.light, 1.0);
}

fn palm(img: &mut RgbaImage, x: f32, y: f32, s: f32, lk: &Look) {
    stroke(img, (x, y + s), (x + s * 0.2, y - s * 0.4), (s * 0.18).max(1.0), [0x6E, 0x58, 0x38], 1.0);
    let top = (x + s * 0.2, y - s * 0.45);
    for (dx, dy) in [(-1.0, 0.2), (1.0, 0.25), (-0.6, -0.5), (0.7, -0.45), (0.0, 0.55)] {
        stroke(img, top, (top.0 + dx * s * 0.75, top.1 + dy * s * 0.6), (s * 0.2).max(1.0), lk.dark, 1.0);
    }
}

fn rock(img: &mut RgbaImage, x: f32, y: f32, s: f32, lk: &Look, seed: u32) {
    disc(img, x + s * 0.2, y + s * 0.25, s, INK, 0.4);
    ellipse(img, x, y, s * (0.9 + h01(seed as i32, 1, 3) * 0.3), s * 0.75, lk.dark, 1.0);
    disc(img, x + s * 0.35, y - s * 0.15, s * 0.55, lk.dark, 1.0);
    disc(img, x - s * 0.25, y - s * 0.25, s * 0.35, lk.light, 0.8);
}

/// Scatters `n` points inside the hex interior (deterministic per hex), sorted top to bottom.
fn scatter(hex: Hex, n: usize, spread: f32, r: f32) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    let mut k = 0u32;
    while pts.len() < n && k < 200 {
        let a = h01(hex.col, hex.row, 17 + k) * std::f32::consts::TAU;
        let d = h01(hex.col, hex.row, 91 + k).sqrt() * spread * r;
        let p = (a.cos() * d, a.sin() * d * 0.85);
        if pts.iter().all(|q: &(f32, f32)| ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt() > r * 0.24) {
            pts.push(p);
        }
        k += 1;
    }
    pts.sort_by(|a, b| a.1.total_cmp(&b.1));
    pts
}

fn house(img: &mut RgbaImage, x: f32, y: f32, w: f32, lk: &Look, flat_roof: bool) {
    let h = w * 0.62;
    rect(img, (x + w * 0.12) as i32, (y + w * 0.12) as i32, w as i32, h as i32, INK, 0.35);
    rect(img, x as i32, y as i32, w as i32, h as i32, lk.light, 1.0);
    if flat_roof {
        rect(img, x as i32, y as i32, w as i32, (h * 0.25).max(1.0) as i32, lk.dark, 1.0);
    } else {
        let roof_h = (h * 0.55).max(2.0) as i32;
        for i in 0..roof_h {
            let inset = (i as f32 * 0.25) as i32;
            rect(img, x as i32 - 1 + inset, y as i32 - roof_h + i + 1, w as i32 + 2 - 2 * inset, 1, lk.dark, 1.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_terrain_symbols(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, t: TerrainType, theme: CampaignTheme, hex: Hex, lk: &Look) {
    use TerrainType::*;
    let (fx, fy) = (cx as f32, cy as f32);
    let space = theme == CampaignTheme::Space;
    let desert = theme == CampaignTheme::Desert;
    match t {
        Clear | Road | River | Bridge => {
            // Sparse grass ticks (dunes ripples in desert, stars in space).
            for (i, (px, py)) in scatter(hex, 6, 0.7, r).into_iter().enumerate() {
                let (x, y) = (fx + px, fy + py);
                if space {
                    put(img, x as i32, y as i32, if i % 3 == 0 { PAPER } else { lk.light });
                } else if desert {
                    stroke(img, (x - r * 0.08, y), (x + r * 0.08, y - r * 0.02), 1.0, lk.dark, 0.7);
                } else {
                    stroke(img, (x, y), (x - r * 0.03, y - r * 0.08), 1.0, lk.light, 0.85);
                    stroke(img, (x + r * 0.04, y), (x + r * 0.06, y - r * 0.07), 1.0, lk.dark, 0.85);
                }
            }
        }
        Forest => {
            let n = if r >= 28.0 { 7 } else { 5 };
            for (i, (px, py)) in scatter(hex, n, 0.62, r).into_iter().enumerate() {
                let s = r * (0.15 + h01(hex.col + i as i32, hex.row, 5) * 0.05);
                if space {
                    rock(img, fx + px, fy + py, s * 0.85, lk, hash(hex.col, hex.row, i as u32));
                } else if desert {
                    if i == 0 {
                        ellipse(img, fx, fy + r * 0.1, r * 0.3, r * 0.14, water_tones(theme).1, 1.0);
                    } else if i < 4 {
                        palm(img, fx + px, fy + py, s * 1.3, lk);
                    }
                } else {
                    tree(img, fx + px, fy + py, s, lk);
                }
            }
        }
        Hill => {
            if space {
                for_hex_pixels(cx, cy, r * 0.82, |x, y, dx, dy| {
                    let n = h01(x / 2, y / 2, 7) * 0.5 + (1.0 - (dx * dx + dy * dy).sqrt() / r) * 0.6;
                    if n > 0.55 {
                        blend(img, x, y, if n > 0.8 { lk.light } else { lk.dark }, 0.8);
                    }
                });
            } else if desert {
                for k in 0..3 {
                    let y0 = fy - r * 0.35 + k as f32 * r * 0.3;
                    let steps = 10;
                    for i in 0..steps {
                        let t0 = i as f32 / steps as f32;
                        let t1 = (i + 1) as f32 / steps as f32;
                        let x0 = fx - r * 0.55 + t0 * r * 1.1;
                        let x1 = fx - r * 0.55 + t1 * r * 1.1;
                        let wave = |t: f32| (t * std::f32::consts::TAU + k as f32).sin() * r * 0.06;
                        stroke(img, (x0, y0 + wave(t0)), (x1, y0 + wave(t1)), (r * 0.06).max(1.0), lk.dark, 0.9);
                        stroke(img, (x0, y0 + wave(t0) - r * 0.06), (x1, y0 + wave(t1) - r * 0.06), 1.0, lk.light, 0.8);
                    }
                }
            } else {
                // Contour lines: concentric rings, lit from the north-west.
                let (hx, hy) = (fx, fy + r * 0.08);
                for_hex_pixels(cx, cy, r * 0.86, |x, y, _, _| {
                    let (dx, dy) = ((x as f32 + 0.5 - hx) / (r * 0.72), (y as f32 + 0.5 - hy) / (r * 0.5));
                    let e = (dx * dx + dy * dy).sqrt();
                    for k in [0.32f32, 0.62, 0.92] {
                        if (e - k).abs() < 0.055 {
                            let lit = dx + dy < -0.2;
                            blend(img, x, y, if lit { lk.light } else { lk.dark }, 0.95);
                        }
                    }
                    if e < 0.2 {
                        blend(img, x, y, lk.light, 0.35);
                    }
                });
            }
        }
        Mountain => {
            if space {
                let (sx, sy, sr) = (fx, fy, r * 0.48);
                disc(img, sx + sr * 0.18, sy + sr * 0.2, sr, INK, 0.45);
                disc(img, sx, sy, sr, lk.dark, 1.0);
                disc(img, sx - sr * 0.2, sy - sr * 0.22, sr * 0.72, mix(lk.dark, lk.light, 0.45), 1.0);
                disc(img, sx - sr * 0.38, sy - sr * 0.4, sr * 0.3, lk.light, 1.0);
                disc(img, sx + sr * 0.3, sy + sr * 0.25, sr * 0.18, lk.dark, 1.0);
            } else if desert {
                let (top, bot) = (fy - r * 0.3, fy + r * 0.35);
                for y in top as i32..=bot as i32 {
                    let t = (y as f32 - top) / (bot - top);
                    let half = r * (0.3 + t * 0.32);
                    let band = ((t * 5.0) as i32) % 2 == 0;
                    rect(img, (fx - half) as i32, y, (half * 2.0) as i32, 1, if band { lk.base } else { lk.dark }, 1.0);
                    put(img, (fx - half) as i32, y, lk.light);
                }
                rect(img, (fx - r * 0.3) as i32, top as i32, (r * 0.6) as i32, 2, lk.light, 1.0);
            } else {
                // Two peaks with a lit west face, shaded east face and snow caps.
                for (ox, h, w) in [(-0.14f32, 0.78f32, 0.44f32), (0.26, 0.55, 0.32)] {
                    let (px, base_y) = (fx + ox * r, fy + r * 0.42);
                    let top = base_y - h * r;
                    for y in top as i32..=base_y as i32 {
                        let t = (y as f32 - top) / (base_y - top);
                        let half = w * r * t;
                        for x in (px - half) as i32..=(px + half) as i32 {
                            let west = (x as f32) < px;
                            let snow = t < 0.3;
                            let c = match (snow, west) {
                                (true, true) => PAPER,
                                (true, false) => mix(PAPER, lk.dark, 0.35),
                                (false, true) => lk.light,
                                (false, false) => lk.dark,
                            };
                            put(img, x, y, if snow { c } else { mix(c, lk.base, 0.35) });
                        }
                    }
                }
            }
        }
        Town | City => {
            if space {
                let rr = if t == City { r * 0.42 } else { r * 0.3 };
                for_hex_pixels(cx, cy, r, |x, y, _, _| {
                    let d = ((x as f32 + 0.5 - fx).powi(2) + (y as f32 + 0.5 - fy).powi(2)).sqrt();
                    if (d - rr).abs() < (r * 0.05).max(1.0) {
                        blend(img, x, y, lk.dark, 1.0);
                    }
                });
                disc(img, fx, fy, rr * 0.42, lk.light, 1.0);
                for k in 0..6 {
                    let a = k as f32 * 1.047;
                    put(img, (fx + a.cos() * rr) as i32, (fy + a.sin() * rr) as i32, BRASS);
                }
                if t == City {
                    stroke(img, (fx - rr * 1.5, fy), (fx + rr * 1.5, fy), (r * 0.08).max(1.0), lk.dark, 1.0);
                }
            } else if t == Town {
                let w = r * 0.3;
                for (ox, oy) in [(-0.42f32, -0.05f32), (0.08, -0.22), (-0.12, 0.28), (0.3, 0.18)] {
                    house(img, fx + ox * r, fy + oy * r, w, lk, desert);
                }
            } else {
                // City: paved blocks in a grid with streets left between them.
                let bw = r * 0.26;
                for gy in 0..3 {
                    for gx in 0..3 {
                        let x = fx - r * 0.5 + gx as f32 * (bw + r * 0.09);
                        let y = fy - r * 0.42 + gy as f32 * (bw * 0.75 + r * 0.08);
                        if (gx == 0 || gx == 2) && (gy == 0 || gy == 2) && h01(hex.col + gx, hex.row + gy, 3) < 0.35 {
                            continue;
                        }
                        house(img, x, y, bw, lk, true);
                    }
                }
            }
        }
        Fort => {
            // Bastioned trace: a pentagon with arrowhead bastions; square fort in the desert.
            let pts: Vec<(f32, f32)> = if desert {
                (0..4).map(|i| {
                    let a = std::f32::consts::FRAC_PI_4 + i as f32 * std::f32::consts::FRAC_PI_2;
                    (fx + a.cos() * r * 0.46, fy + a.sin() * r * 0.42)
                }).collect()
            } else {
                (0..5).map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
                    (fx + a.cos() * r * 0.44, fy + a.sin() * r * 0.42)
                }).collect()
            };
            let n = pts.len();
            for i in 0..n {
                stroke(img, (pts[i].0 + 1.5, pts[i].1 + 1.5), (pts[(i + 1) % n].0 + 1.5, pts[(i + 1) % n].1 + 1.5), r * 0.12, INK, 0.4);
            }
            for_hex_pixels(cx, cy, r * 0.36, |x, y, _, _| blend(img, x, y, lk.dark, 0.55));
            for i in 0..n {
                stroke(img, pts[i], pts[(i + 1) % n], r * 0.11, if space { lk.dark } else { lk.light }, 1.0);
            }
            for p in &pts {
                if desert || space {
                    rect(img, (p.0 - r * 0.08) as i32, (p.1 - r * 0.08) as i32, (r * 0.16) as i32, (r * 0.16) as i32, lk.light, 1.0);
                } else {
                    disc(img, p.0, p.1, r * 0.1, lk.light, 1.0);
                    disc(img, p.0, p.1, r * 0.04, lk.dark, 1.0);
                }
            }
        }
        Swamp => {
            if space {
                for k in 0..3 {
                    let rr = r * (0.22 + k as f32 * 0.17);
                    for_hex_pixels(cx, cy, r * 0.9, |x, y, dx, dy| {
                        let d = (dx * dx + dy * dy).sqrt();
                        if (d - rr).abs() < 0.8 && h01(x / 3, y / 3, 11 + k) > 0.35 {
                            blend(img, x, y, lk.light, 0.8);
                        }
                    });
                }
            } else {
                for (i, (px, py)) in scatter(hex, 4, 0.55, r).into_iter().enumerate() {
                    let (x, y) = (fx + px, fy + py);
                    if i % 2 == 0 {
                        ellipse(img, x, y, r * 0.2, r * 0.08, lk.light, 0.95);
                    } else {
                        for k in -1..=1 {
                            let xx = x + k as f32 * r * 0.06;
                            stroke(img, (xx, y + r * 0.06), (xx + k as f32 * r * 0.03, y - r * 0.12), 1.0, lk.dark, 1.0);
                        }
                    }
                }
            }
        }
        Water => {
            for (px, py) in scatter(hex, 4, 0.6, r) {
                let (x, y) = (fx + px, fy + py);
                if space {
                    put(img, x as i32, y as i32, lk.light);
                } else {
                    stroke(img, (x - r * 0.1, y), (x - r * 0.03, y - r * 0.04), 1.0, lk.light, 0.9);
                    stroke(img, (x - r * 0.03, y - r * 0.04), (x + r * 0.04, y), 1.0, lk.light, 0.9);
                    stroke(img, (x + r * 0.04, y), (x + r * 0.11, y - r * 0.04), 1.0, lk.light, 0.9);
                }
            }
        }
        Airfield => {
            let (w, h) = (r * 1.15, r * 0.26);
            rect(img, (fx - w / 2.0 + 2.0) as i32, (fy + 2.0) as i32, w as i32, h as i32, INK, 0.35);
            rect(img, (fx - w / 2.0) as i32, fy as i32, w as i32, h as i32, lk.dark, 1.0);
            let dash = (r * 0.12).max(2.0) as i32;
            let mut x = (fx - w / 2.0 + r * 0.08) as i32;
            while x < (fx + w / 2.0 - r * 0.08) as i32 {
                rect(img, x, (fy + h / 2.0) as i32, dash, 1, lk.light, 1.0);
                x += dash * 2;
            }
            // Hangar.
            rect(img, (fx - r * 0.42) as i32, (fy - r * 0.32) as i32, (r * 0.3) as i32, (r * 0.2) as i32, lk.light, 1.0);
            rect(img, (fx - r * 0.42) as i32, (fy - r * 0.32) as i32, (r * 0.3) as i32, 2, lk.dark, 1.0);
        }
    }
}

/// Sand-coloured shoreline along every edge of a water hex that faces land.
fn draw_shore(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, land_dirs: &[usize], theme: CampaignTheme) {
    if theme == CampaignTheme::Space {
        return;
    }
    let sand = [0xB6, 0xA7, 0x7E];
    for &d in land_dirs {
        let e = DIR_EDGE[d];
        let (a, b) = (vertex(cx, cy, r * 0.93, e), vertex(cx, cy, r * 0.93, (e + 1) % 6));
        stroke(img, a, b, (r * 0.09).max(1.5), sand, 0.9);
    }
}

// ------------------------------------------------------------------ pixel font (3×5)

/// 5-row pixel glyph: (row bits, width, diacritic mark). Most glyphs are 3 px wide; M, N and W
/// get 4 px so they stay unmistakable. Marks: 1 = dot/acute above, 2 = ogonek below, 3 = stroke.
fn glyph(ch: char) -> Option<([u8; 5], i32, i8)> {
    let (base, mark) = match ch {
        'Ą' => ('A', 2),
        'Ć' => ('C', 1),
        'Ę' => ('E', 2),
        'Ł' => ('L', 3),
        'Ń' => ('N', 1),
        'Ó' => ('O', 1),
        'Ś' => ('S', 1),
        'Ź' | 'Ż' => ('Z', 1),
        c => (c.to_ascii_uppercase(), 0),
    };
    let (g, w): ([u8; 5], i32) = match base {
        'A' => ([2, 5, 7, 5, 5], 3),
        'B' => ([6, 5, 6, 5, 6], 3),
        'C' => ([3, 4, 4, 4, 3], 3),
        'D' => ([6, 5, 5, 5, 6], 3),
        'E' => ([7, 4, 6, 4, 7], 3),
        'F' => ([7, 4, 6, 4, 4], 3),
        'G' => ([3, 4, 5, 5, 3], 3),
        'H' => ([5, 5, 7, 5, 5], 3),
        'I' => ([7, 2, 2, 2, 7], 3),
        'J' => ([1, 1, 1, 5, 2], 3),
        'K' => ([5, 5, 6, 5, 5], 3),
        'L' => ([4, 4, 4, 4, 7], 3),
        'M' => ([9, 15, 15, 9, 9], 4),
        'N' => ([9, 13, 11, 9, 9], 4),
        'O' => ([2, 5, 5, 5, 2], 3),
        'P' => ([6, 5, 6, 4, 4], 3),
        'Q' => ([2, 5, 5, 6, 3], 3),
        'R' => ([6, 5, 6, 5, 5], 3),
        'S' => ([3, 4, 2, 1, 6], 3),
        'T' => ([7, 2, 2, 2, 2], 3),
        'U' => ([5, 5, 5, 5, 7], 3),
        'V' => ([5, 5, 5, 5, 2], 3),
        'W' => ([9, 9, 15, 15, 9], 4),
        'X' => ([5, 5, 2, 5, 5], 3),
        'Y' => ([5, 5, 2, 2, 2], 3),
        'Z' => ([7, 1, 2, 4, 7], 3),
        '0' => ([7, 5, 5, 5, 7], 3),
        '1' => ([2, 6, 2, 2, 7], 3),
        '2' => ([6, 1, 2, 4, 7], 3),
        '3' => ([6, 1, 2, 1, 6], 3),
        '4' => ([5, 5, 7, 1, 1], 3),
        '5' => ([7, 4, 6, 1, 6], 3),
        '6' => ([3, 4, 6, 5, 2], 3),
        '7' => ([7, 1, 2, 2, 2], 3),
        '8' => ([2, 5, 2, 5, 2], 3),
        '9' => ([2, 5, 3, 1, 6], 3),
        _ => return None,
    };
    Some((g, w, mark))
}

fn draw_text(img: &mut RgbaImage, x: i32, y: i32, s: &str, sc: i32, c: C) {
    let mut cx = x;
    for ch in s.chars() {
        let Some((rows, w, mark)) = glyph(ch) else {
            cx += 4 * sc;
            continue;
        };
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..w {
                if bits >> (w - 1 - rx) & 1 == 1 {
                    rect(img, cx + rx * sc, y + ry as i32 * sc, sc, sc, c, 1.0);
                }
            }
        }
        match mark {
            1 => rect(img, cx + (w - 1) * sc, y - sc - sc / 2, sc, sc, c, 1.0),
            2 => rect(img, cx + (w - 1) * sc, y + 5 * sc, sc, sc, c, 1.0),
            3 => rect(img, cx + sc, y + 2 * sc, sc, sc, c, 1.0),
            _ => {}
        }
        cx += (w + 1) * sc;
    }
}

/// Small five-pointed brass star (5×5 pattern scaled by `sc`), top-left at (x, y).
fn star(img: &mut RgbaImage, x: i32, y: i32, sc: i32) {
    const S: [u8; 5] = [0b00100, 0b01110, 0b11111, 0b01110, 0b01010];
    for (ry, bits) in S.iter().enumerate() {
        for rx in 0..5 {
            if bits >> (4 - rx) & 1 == 1 {
                rect(img, x + rx * sc, y + ry as i32 * sc, sc, sc, BRASS, 1.0);
            }
        }
    }
}

// ------------------------------------------------------------------ counters

/// Tactical class symbol inside the counter's frame (bx, by, bw, bh), drawn in `ink`.
#[allow(clippy::too_many_arguments)]
fn class_symbol(img: &mut RgbaImage, ut: &UnitType, bx: f32, by: f32, bw: f32, bh: f32, lw: f32, ink: C) {
    let (l, t, r, b) = (bx, by, bx + bw, by + bh);
    let (mx, my) = (bx + bw / 2.0, by + bh / 2.0);
    let cross = |img: &mut RgbaImage| {
        stroke(img, (l, t), (r, b), lw, ink, 1.0);
        stroke(img, (l, b), (r, t), lw, ink, 1.0);
    };
    if ut.is_engineer {
        // Engineers: a comb (bridging symbol).
        stroke(img, (l + bw * 0.22, my - bh * 0.12), (r - bw * 0.22, my - bh * 0.12), lw, ink, 1.0);
        for k in 0..3 {
            let x = l + bw * 0.22 + k as f32 * (bw * 0.56 / 2.0);
            stroke(img, (x, my - bh * 0.12), (x, my + bh * 0.22), lw, ink, 1.0);
        }
        return;
    }
    match ut.class {
        UnitClass::Infantry => cross(img),
        UnitClass::EliteInfantry => {
            cross(img);
            rect(img, l as i32, t as i32, bw as i32, (bh * 0.26).max(2.0) as i32, ink, 1.0);
        }
        UnitClass::Skirmisher => {
            cross(img);
            let th = bh * 0.3;
            for i in 0..th as i32 {
                let half = (th - i as f32) * 0.8;
                rect(img, (mx - half) as i32, (b - th + i as f32) as i32, (half * 2.0).max(1.0) as i32, 1, ink, 1.0);
            }
        }
        UnitClass::Cavalry => stroke(img, (l, b), (r, t), lw, ink, 1.0),
        UnitClass::Armor => {
            let (rx, ry) = (bw * 0.34, bh * 0.26);
            for y in (my - ry - lw) as i32..=(my + ry + lw) as i32 {
                for x in (mx - rx - lw) as i32..=(mx + rx + lw) as i32 {
                    let (dx, dy) = ((x as f32 + 0.5 - mx).abs() - (rx - ry), y as f32 + 0.5 - my);
                    let d = if dx > 0.0 { (dx * dx + dy * dy).sqrt() } else { dy.abs() };
                    if (d - ry).abs() <= lw / 2.0 + 0.3 {
                        blend(img, x, y, ink, 1.0);
                    }
                }
            }
        }
        UnitClass::Artillery => disc(img, mx, my, bh * 0.2, ink, 1.0),
        UnitClass::AntiAir => {
            for x in l as i32..=r as i32 {
                let tt = (x as f32 - mx) / (bw * 0.42);
                if tt.abs() <= 1.0 {
                    let y = b - bh * 0.18 - (1.0 - tt * tt).sqrt() * bh * 0.55;
                    rect(img, x, y as i32, 1, lw.max(1.0) as i32, ink, 1.0);
                }
            }
            disc(img, mx, b - bh * 0.3, bh * 0.13, ink, 1.0);
        }
        UnitClass::Naval => {
            stroke(img, (mx, t + bh * 0.15), (mx, b - bh * 0.15), lw, ink, 1.0);
            stroke(img, (mx - bw * 0.14, t + bh * 0.3), (mx + bw * 0.14, t + bh * 0.3), lw, ink, 1.0);
            stroke(img, (mx - bw * 0.2, b - bh * 0.38), (mx, b - bh * 0.15), lw, ink, 1.0);
            stroke(img, (mx + bw * 0.2, b - bh * 0.38), (mx, b - bh * 0.15), lw, ink, 1.0);
            if ut.is_carrier {
                rect(img, (l + bw * 0.1) as i32, (t + bh * 0.08) as i32, (bw * 0.8) as i32, lw.max(1.0) as i32, ink, 1.0);
            }
        }
        UnitClass::AirFighter | UnitClass::AirBomber => {
            let rr = bh * 0.22;
            for s in [-1.0f32, 1.0] {
                let ccx = mx + s * rr * 1.05;
                for y in (my - rr - 1.0) as i32..=(my + rr + 1.0) as i32 {
                    for x in (ccx - rr - 1.0) as i32..=(ccx + rr + 1.0) as i32 {
                        let d = ((x as f32 + 0.5 - ccx).powi(2) + (y as f32 + 0.5 - my).powi(2)).sqrt();
                        if (d - rr).abs() <= lw / 2.0 + 0.3 {
                            blend(img, x, y, ink, 1.0);
                        }
                    }
                }
            }
            if ut.class == UnitClass::AirBomber {
                rect(img, (mx - bw * 0.3) as i32, (b - bh * 0.16) as i32, (bw * 0.6) as i32, lw.max(1.0) as i32, ink, 1.0);
            }
        }
        UnitClass::Fortification => {
            let y = my;
            let step = bw / 6.0;
            for k in 0..6 {
                let x0 = l + k as f32 * step;
                let up = k % 2 == 0;
                let yy = if up { y - bh * 0.18 } else { y + bh * 0.05 };
                stroke(img, (x0, yy), (x0 + step, yy), lw, ink, 1.0);
                stroke(img, (x0 + step, y - bh * 0.18), (x0 + step, y + bh * 0.05), lw, ink, 1.0);
            }
        }
        UnitClass::Transport => {
            disc(img, mx - bw * 0.18, my, bh * 0.14, ink, 1.0);
            disc(img, mx + bw * 0.18, my, bh * 0.14, ink, 1.0);
        }
    }
}

/// A thick cardboard counter centred at (cx, cy) for a hex of radius `r`.
#[allow(clippy::too_many_arguments)]
fn draw_counter(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, unit: &Unit, game: &GameState, other_layer: bool) {
    let ut = game.unit_type(&unit.type_id);
    let own = unit.side == Side::Player;
    let can_act = own && game.unit_can_act(unit);

    let w = (r * 1.5).round() as i32;
    let h = (r * 1.12).round() as i32;
    let x0 = cx - w / 2;
    let y0 = cy - h / 2 + (r * 0.16) as i32;
    let sc = if h >= 34 { 2 } else { 1 };
    let pad = (r / 12.0).round().max(2.0) as i32;
    let lift = (r / 14.0).round().max(2.0) as i32;

    let mut face = match unit.side {
        Side::Player => if unit.is_core { [0x46, 0x67, 0x88] } else { [0x55, 0x66, 0x72] },
        Side::Enemy => [0x8C, 0x48, 0x3E],
    };
    if own && !can_act {
        face = mix(face, TABLE, 0.42);
    }
    let ink = if own && !can_act { mix(PAPER, face, 0.35) } else { PAPER };

    // Shadow, body with a soft top-to-bottom light falloff, bevel and keyline.
    rect(img, x0 + lift, y0 + lift, w, h, INK, 0.5);
    for yy in 0..h {
        let f = 1.06 - 0.12 * yy as f32 / h as f32;
        rect(img, x0, y0 + yy, w, 1, shade(face, f), 1.0);
    }
    rect(img, x0, y0, w, 1, mix(face, PAPER, 0.4), 1.0);
    rect(img, x0, y0, 1, h, mix(face, PAPER, 0.3), 1.0);
    rect(img, x0, y0 + h - 1, w, 1, shade(face, 0.55), 1.0);
    rect(img, x0 + w - 1, y0, 1, h, shade(face, 0.6), 1.0);
    for (x, y, ww, hh) in [(x0 - 1, y0 - 1, w + 2, 1), (x0 - 1, y0 + h, w + 2, 1), (x0 - 1, y0, 1, h), (x0 + w, y0, 1, h)] {
        rect(img, x, y, ww, hh, INK, 0.85);
    }

    // Top band: type code (left) and veteran stars (right).
    let code: String = game.unit_effective_type(unit).short.chars().take(3).collect();
    draw_text(img, x0 + pad, y0 + pad, &code, sc, ink);

    // Veteran rank, top right: a brass star, followed by the count when above one star.
    let stars = unit.stars();
    if stars > 0 {
        let num = if stars > 1 { stars.to_string() } else { String::new() };
        let num_w = if num.is_empty() { 0 } else { 4 * sc };
        let sx = x0 + w - pad - 5 - num_w - if num.is_empty() { 0 } else { 1 };
        let sy = y0 + pad + (5 * sc - 5) / 2;
        star(img, sx, sy, 1);
        if !num.is_empty() {
            draw_text(img, sx + 6, y0 + pad, &num, sc, BRASS);
        }
    }

    // Tactical symbol in its frame.
    let bw = (w as f32 * 0.52).round();
    let bh = (h as f32 * 0.34).round();
    let bx = (cx as f32 - bw / 2.0).round();
    let by = (y0 as f32 + h as f32 * 0.5 - bh / 2.0 + sc as f32).round();
    let lw = if bw >= 24.0 { 2.0 } else { 1.0 };
    let frame = |img: &mut RgbaImage| {
        rect(img, bx as i32, by as i32, bw as i32, lw as i32, ink, 1.0);
        rect(img, bx as i32, (by + bh) as i32 - lw as i32, bw as i32, lw as i32, ink, 1.0);
        rect(img, bx as i32, by as i32, lw as i32, bh as i32, ink, 1.0);
        rect(img, (bx + bw) as i32 - lw as i32, by as i32, lw as i32, bh as i32, ink, 1.0);
    };
    frame(img);
    class_symbol(img, ut, bx + lw, by + lw, bw - 2.0 * lw, bh - 2.0 * lw, lw, ink);
    if unit.embarked {
        // Motorised: wheels under the frame.
        disc(img, bx + bw * 0.28, by + bh + sc as f32 * 1.5, sc as f32 * 1.2, ink, 1.0);
        disc(img, bx + bw * 0.72, by + bh + sc as f32 * 1.5, sc as f32 * 1.2, ink, 1.0);
    }

    // Bottom band: strength (left) and action pips (right).
    let strength_col = if own && unit.strength <= 3 {
        mix(RED, PAPER, 0.25)
    } else if own && unit.is_core {
        BRASS
    } else {
        ink
    };
    let s_txt = unit.strength.to_string();
    let ty = y0 + h - pad - 5 * sc;
    draw_text(img, x0 + pad, ty, &s_txt, sc, strength_col);
    if own {
        let (can_move, can_attack) = game.unit_action_flags(unit);
        let pip = 2 * sc + 1;
        let px = x0 + w - pad - 2 * pip - sc;
        let py = ty + (5 * sc - pip) / 2;
        let move_col = if ut.has_recon_move() { BRASS } else { PAPER };
        for (i, (on, col)) in [(can_move, move_col), (can_attack, RED)].into_iter().enumerate() {
            let x = px + i as i32 * (pip + sc);
            if on {
                rect(img, x, py, pip, pip, col, 1.0);
            } else {
                rect(img, x, py, pip, pip, shade(face, 0.7), 1.0);
            }
        }
    }

    // Aura: brass diamond (source) or dot (receiving) at the top centre.
    let aura_src = ut.aura_bonus > 0;
    if aura_src || game.aura_bonus_for(unit.id) > 0 {
        let (ax, ay) = (cx, y0 + pad + 2 * sc);
        let rr = if aura_src { 2 * sc } else { sc };
        for dy in -rr..=rr {
            let half = rr - dy.abs();
            rect(img, ax - half, ay + dy, 2 * half + 1, 1, BRASS, 1.0);
        }
    }

    // Another unit shares this hex in the other layer: brass corner tab.
    if other_layer {
        let tab = 3 * sc + 2;
        for i in 0..tab {
            rect(img, x0 + w - tab + i, y0 - 1, tab - i, 1, BRASS, 1.0);
        }
    }
}

// ------------------------------------------------------------------ objectives

fn draw_objective(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, owner: Option<Side>, victory: bool, deploy: bool) {
    let col = match owner {
        Some(Side::Player) => BLUE,
        Some(Side::Enemy) => RED,
        None => PAPER,
    };
    let (px, top) = (cx as f32 - r * 0.46, cy as f32 - r * 0.8);
    let pole_h = r * 0.42;
    stroke(img, (px + 1.0, top + 1.0), (px + 1.0, top + pole_h + 1.0), 1.5, INK, 0.5);
    stroke(img, (px, top), (px, top + pole_h), 1.5, PAPER, 1.0);
    let (fw, fh) = (r * 0.3, r * 0.2);
    rect(img, px as i32 + 1, top as i32, fw as i32, fh as i32, col, 1.0);
    rect(img, px as i32 + 1, (top + fh) as i32 - 1, fw as i32, 1, shade(col, 0.7), 1.0);
    if victory {
        let (sx, sy, s) = (px + fw + r * 0.16, top + fh * 0.5, (r * 0.1).max(2.0));
        for k in 0..5 {
            let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / 5.0;
            stroke(img, (sx, sy), (sx + a.cos() * s * 1.4, sy + a.sin() * s * 1.4), (s * 0.7).max(1.0), BRASS, 1.0);
        }
        disc(img, sx, sy, s * 0.6, BRASS, 1.0);
    }
    if deploy {
        let (dx, dy, s) = (cx as f32 + r * 0.46, top + fh * 0.5, (r * 0.09).max(2.0));
        stroke(img, (dx - s, dy), (dx + s, dy), (s * 0.7).max(1.0), BRASS, 1.0);
        stroke(img, (dx, dy - s), (dx, dy + s), (s * 0.7).max(1.0), BRASS, 1.0);
    }
}

// ------------------------------------------------------------------ board

/// Renders the visible part of the battle board into a `w × h` image.
pub fn render_board(img_w: u32, img_h: u32, app: &App, game: &GameState, r: f32, dx: i32, dy: i32) -> RgbaImage {
    let mut img = RgbaImage::from_pixel(img_w, img_h, Rgba([TABLE[0], TABLE[1], TABLE[2], 255]));
    let zoom = app.gfx_zoom();
    let theme = game.active_theme();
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

    // 1. Ground.
    for &(hex, cx, cy) in &cells {
        if !game.is_explored_by_player(hex) {
            // Unknown ground: diagonal hatching, as unsurveyed areas are marked on staff maps.
            for_hex_pixels(cx, cy, r + 0.6, |x, y, _, _| {
                let hatch = (x + y).rem_euclid(7) == 0;
                put(&mut img, x, y, if hatch { mix(TABLE, PAPER, 0.14) } else { shade(TABLE, 0.92) });
            });
            continue;
        }
        let t = game.terrain_at(hex);
        let lk = look(t, theme);
        fill_base(&mut img, cx, cy, r, &lk, hash(hex.col, hex.row, 1));
    }

    // 2. Linear features: rivers, then roads, then shorelines.
    for &(hex, cx, cy) in &cells {
        if !game.is_explored_by_player(hex) {
            continue;
        }
        let t = game.terrain_at(hex);
        let (fx, fy) = (cx as f32, cy as f32);
        let nbs = hex.neighbors();
        let link = |pred: &dyn Fn(TerrainType) -> bool| -> Vec<usize> {
            (0..6).filter(|&d| game.in_bounds(nbs[d]) && pred(game.terrain_at(nbs[d]))).collect()
        };
        if matches!(t, TerrainType::River | TerrainType::Bridge) {
            draw_river(&mut img, fx, fy, r, &link(&is_water_like), theme);
        }
        if t == TerrainType::Water {
            let land: Vec<usize> = (0..6)
                .filter(|&d| game.in_bounds(nbs[d]) && !is_water_like(game.terrain_at(nbs[d])))
                .collect();
            draw_shore(&mut img, fx, fy, r, &land, theme);
        }
        if is_road_like(t) {
            let hub = matches!(t, TerrainType::Town | TerrainType::City | TerrainType::Fort | TerrainType::Airfield);
            let roads = link(&|n| matches!(n, TerrainType::Road | TerrainType::Bridge) || (!hub && is_road_like(n)));
            draw_roads(&mut img, fx, fy, r, &roads, theme, hub);
        }
    }

    // 3. Terrain symbols, then fog over areas out of sight, then the hairline grid.
    for &(hex, cx, cy) in &cells {
        if !game.is_explored_by_player(hex) {
            continue;
        }
        let t = game.terrain_at(hex);
        let lk = look(t, theme);
        draw_terrain_symbols(&mut img, cx, cy, r, t, theme, hex, &lk);
        if !game.is_visible_to_player(hex) {
            wash_hex(&mut img, cx, cy, r + 0.6, TABLE, 0.5);
        }
    }
    for &(_, cx, cy) in &cells {
        hex_outline(&mut img, cx, cy, r, 1.0, INK, 0.22, 1.0);
    }

    // 4. Pencil highlights.
    let bw = (r / 11.0).clamp(2.0, 4.0);
    for &(hex, cx, cy) in &cells {
        let deploy = game.deployment_phase && game.deployment_hexes.contains(&hex);
        if deploy {
            wash_hex(&mut img, cx, cy, r - 1.0, BLUE, 0.16);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw * 0.6, BLUE, 0.7, 0.32);
        }
        if app.transport_reachable.contains_key(&hex) {
            wash_hex(&mut img, cx, cy, r - 1.0, BRASS, 0.2);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw * 0.7, BRASS, 0.75, 1.0);
        }
        if app.reachable.contains_key(&hex) {
            wash_hex(&mut img, cx, cy, r - 1.0, BLUE, 0.22);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw * 0.7, BLUE, 0.8, 1.0);
        }
        if app.attackable_hexes.contains(&hex) {
            wash_hex(&mut img, cx, cy, r - 1.0, RED, 0.3);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw, RED, 1.0, 1.0);
        }
        if app.ai_highlight_target == Some(hex) {
            let c = if app.ai_highlight_is_attack { RED } else { BRASS };
            wash_hex(&mut img, cx, cy, r - 1.0, c, 0.3);
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw, c, 1.0, 1.0);
        }
        if app.ai_highlight_actor == Some(hex) {
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw, BRASS, 1.0, 1.0);
        }
    }

    // 5. Objectives and counters.
    for &(hex, cx, cy) in &cells {
        if !game.is_explored_by_player(hex) {
            continue;
        }
        if let Some(obj) = game.objectives.get(&hex) {
            draw_objective(&mut img, cx, cy, r, obj.owner, obj.is_victory_hex, obj.is_deploy_hex);
        }
    }
    let selected_pos = app.selected_unit_id.and_then(|id| game.unit_by_id(id)).map(|u| u.pos);
    for &(hex, cx, cy) in &cells {
        if selected_pos == Some(hex) {
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw, PAPER, 1.0, 1.0);
        }
        let visible = game.is_visible_to_player(hex);
        if let Some(unit) = game.unit_at_layer(hex, app.air_layer).filter(|u| u.side == Side::Player || visible) {
            let other = game
                .unit_at_exact_layer(hex, !game.unit_is_air(unit))
                .filter(|u| u.side == Side::Player || visible)
                .is_some();
            draw_counter(&mut img, cx, cy, r, unit, game, other);
        }
    }

    // 6. Cursor: paper corner brackets (never confused with the full selection outline).
    if let Some(cur) = app.gfx_cursor.filter(|_| !app.is_ai_animating()) {
        if let Some(&(_, cx, cy)) = cells.iter().find(|(h, _, _)| *h == cur) {
            hex_outline(&mut img, cx, cy, r - bw / 2.0, bw + 1.0, PAPER, 1.0, 0.3);
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::data::load_all_campaigns;
    use crate::gfx::{BASE_HEX_DX, BASE_HEX_DY, BASE_HEX_R};
    use std::path::Path;

    fn battle_app(campaign_id: &str) -> App {
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        let idx = campaigns.iter().position(|c| c.meta.id == campaign_id).unwrap();
        let mut app = App::new(campaigns, false, true, (8, 16), "Sixel");
        app.start_new_campaign(idx);
        app.launch_current_battle();
        if let Some(g) = app.game.as_mut() {
            g.deployment_phase = false;
        }
        app
    }

    fn render(app: &App, w: u32, h: u32) -> RgbaImage {
        let g = app.game.as_ref().unwrap();
        let z = app.gfx_zoom();
        render_board(w, h, app, g, BASE_HEX_R * z, (BASE_HEX_DX * z).round() as i32, (BASE_HEX_DY * z).round() as i32)
    }

    /// `cargo test --release board_timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn board_timing() {
        let app = battle_app("ww1_west");
        let t = std::time::Instant::now();
        for _ in 0..5 {
            let _ = render(&app, 1600, 900);
        }
        eprintln!("render_board 1600x900: {:?} / frame", t.elapsed() / 5);
    }

    #[test]
    fn board_renders_every_campaign() {
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        for c in &campaigns {
            let app = battle_app(&c.meta.id);
            assert_eq!(render(&app, 400, 300).dimensions(), (400, 300));
        }
    }

    /// Every unit type of a campaign as a counter on plain ground, to judge legibility side by side:
    /// `BLITZ_PREVIEW_DIR=/tmp/x cargo test counter_gallery -- --ignored`
    #[test]
    #[ignore]
    fn counter_gallery() {
        let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
        for id in ["ww1_west", "solar_expanse", "civil_war"] {
            let app = battle_app(id);
            let g = app.game.as_ref().unwrap();
            let types: Vec<&UnitType> = g.campaign.unit_list.iter().filter(|t| !t.is_transport()).collect();
            let r = 34.0f32;
            let cols = 10;
            let rows = types.len().div_ceil(cols) as u32;
            let mut img = RgbaImage::from_pixel(cols as u32 * 64 + 16, rows * 58 + 16, Rgba([0x5B, 0x6A, 0x48, 255]));
            for (i, ut) in types.iter().enumerate() {
                let side = if ut.faction == g.campaign.meta.player_faction.id { Side::Player } else { Side::Enemy };
                let mut u = g.units[0].clone();
                u.type_id = ut.id.clone();
                u.side = side;
                u.experience = (i as i32 % 4) * 110;
                u.strength = 10 - (i as i32 % 3) * 3;
                u.pos = Hex::new(-50, -50);
                let cx = 40 + (i % cols) as i32 * 64;
                let cy = 30 + (i / cols) as i32 * 58;
                draw_counter(&mut img, cx, cy, r, &u, g, false);
            }
            img.save(format!("{}/gallery_{}.png", dir, id)).unwrap();
        }
    }

    /// `BLITZ_PREVIEW_DIR=/tmp/x cargo test board_preview -- --ignored`
    #[test]
    #[ignore]
    fn board_preview() {
        let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
        for id in ["napoleonic", "ww1_desert", "solar_expanse", "civil_war"] {
            let mut app = battle_app(id);
            let g = app.game.as_ref().unwrap();
            if let Some(u) = g.units.iter().find(|u| u.side == Side::Player) {
                let (uid, pos) = (u.id, u.pos);
                app.selected_unit_id = Some(uid);
                app.cursor = pos;
                app.gfx_cursor = Some(pos);
                let g = app.game.as_ref().unwrap();
                let (reach, tr) = g.reachable_split_for_unit(uid);
                app.reachable = reach;
                app.transport_reachable = tr;
                app.attackable_hexes = g.attackable_targets(uid).iter().filter_map(|&t| g.unit_by_id(t)).map(|t| t.pos).collect();
                app.camera_col = (pos.col - 5).max(0);
                app.camera_row = (pos.row - 3).max(0);
            }
            if let Some(g) = app.game.as_mut() {
                g.fow_enabled = false;
                g.recompute_visibility();
                if let Some(u) = g.units.iter_mut().find(|u| u.side == Side::Player) {
                    u.experience = 240;
                }
            }
            render(&app, 1100, 640).save(format!("{}/board_{}.png", dir, id)).unwrap();
            app.gfx_zoom_idx = 4;
            render(&app, 1100, 640).save(format!("{}/board_{}_zoom.png", dir, id)).unwrap();
        }
    }
}
