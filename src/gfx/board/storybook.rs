//! "Bajkowy" (storybook) set for children: picture-book terrain with soft, outlined shapes and
//! round tokens carrying illustrated chibi characters — one character per unit class, dressed
//! for the campaign's art era (ancient, gunpowder, industrial, sci-fi, fantasy). In space
//! battles every class becomes a spaceship whose shape follows its class.

use super::prim::*;
use super::{HexEnv, Pencils, Style};
use crate::data::{ArtEra, CampaignTheme, TerrainType, UnitClass, UnitType};
use crate::game::{GameState, Side, Unit};
use image::RgbaImage;

// ------------------------------------------------------------------ palette

const OUT: C = [0x3A, 0x2A, 0x22];
const WHITE: C = [0xFF, 0xFF, 0xFF];
const SKIN: C = [0xF6, 0xCB, 0xA2];
const CHEEK: C = [0xF2, 0x9A, 0x8C];
const WOOD: C = [0x9A, 0x66, 0x3E];
const WOOD_L: C = [0xC4, 0x8A, 0x58];
const STEEL: C = [0xA9, 0xB4, 0xC0];
const STEEL_D: C = [0x6E, 0x7A, 0x88];
const GOLD: C = [0xF2, 0xB6, 0x32];
const GOLD_L: C = [0xFF, 0xDE, 0x7A];
const TEAM_BLUE: C = [0x3F, 0x7F, 0xD6];
const TEAM_RED: C = [0xD9, 0x53, 0x4A];
const GO: C = [0x5D, 0xBB, 0x63];
const WATER: C = [0x5B, 0xB7, 0xD6];
const WATER_L: C = [0x93, 0xD6, 0xEA];
const SAND: C = [0xEC, 0xD3, 0x98];
const NIGHT: C = [0x1E, 0x2A, 0x4A];

// ------------------------------------------------------------------ outlined shapes

fn ow(r: f32) -> f32 {
    (r / 34.0).max(1.0)
}

fn odisc(img: &mut RgbaImage, x: f32, y: f32, rad: f32, fill: C, o: f32) {
    disc(img, x, y, rad + o, OUT, 1.0);
    disc(img, x, y, rad, fill, 1.0);
}

fn oell(img: &mut RgbaImage, x: f32, y: f32, rx: f32, ry: f32, fill: C, o: f32) {
    ellipse(img, x, y, rx + o, ry + o, OUT, 1.0);
    ellipse(img, x, y, rx, ry, fill, 1.0);
}

fn opoly(img: &mut RgbaImage, pts: &[(f32, f32)], fill: C, o: f32) {
    let n = pts.len();
    for i in 0..n {
        stroke(img, pts[i], pts[(i + 1) % n], 2.0 * o + 0.5, OUT, 1.0);
    }
    polygon(img, pts, fill, 1.0);
}

fn orect(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, fill: C, o: f32) {
    opoly(img, &[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], fill, o);
}

fn oline(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), w: f32, fill: C, o: f32) {
    stroke(img, a, b, w + 2.0 * o, OUT, 1.0);
    stroke(img, a, b, w, fill, 1.0);
}

/// Four-point twinkle star.
fn twinkle(img: &mut RgbaImage, x: f32, y: f32, s: f32, c: C) {
    stroke(img, (x - s, y), (x + s, y), (s * 0.35).max(1.0), c, 1.0);
    stroke(img, (x, y - s), (x, y + s), (s * 0.35).max(1.0), c, 1.0);
    disc(img, x, y, s * 0.35, WHITE, 1.0);
}

/// Five-point star with outline (objectives, veteran rank).
fn star5(img: &mut RgbaImage, x: f32, y: f32, s: f32, fill: C, o: f32) {
    let mut pts = Vec::with_capacity(10);
    for k in 0..10 {
        let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
        let rr = if k % 2 == 0 { s } else { s * 0.45 };
        pts.push((x + a.cos() * rr, y + a.sin() * rr));
    }
    opoly(img, &pts, fill, o);
}

// ------------------------------------------------------------------ terrain looks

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
            Clear | Road | River | Bridge => l(0x24325A, 0x1A2446, 0xFFE27A),
            Forest => l(0x26345C, 0x8C8A9A, 0xC6C2D2),
            Hill => l(0x2A3360, 0xB58AD6, 0xF0B6E0),
            Mountain => l(0x223058, 0xE0905A, 0xFFD08A),
            Town | City | Fort | Airfield => l(0x24325A, 0xB9C6DA, 0xF4F8FF),
            Swamp => l(0x23405A, 0x6CD4B8, 0xB8F2E0),
            Water => l(0x141C38, 0x0E1430, 0x6A7AB8),
        },
        CampaignTheme::Desert => match t {
            Clear | Road | River | Bridge | Airfield => l(0xF0D29A, 0xD9B477, 0xFBE6B8),
            Forest => l(0xEACB8E, 0x5FA85A, 0x8FD07A),
            Hill => l(0xF2CF8E, 0xD7A860, 0xFCE4B0),
            Mountain => l(0xE7C487, 0xC9714A, 0xE89A6C),
            Town | City | Fort => l(0xEDCF96, 0xC98E58, 0xFFF2D6),
            Swamp => l(0xD8D2A6, 0x9AB08A, 0xFFFFFF),
            Water => l(0x5BB7D6, 0x3E9BC0, 0xEAF8FF),
        },
        CampaignTheme::Land => match t {
            Clear | Road | River | Bridge | Airfield => l(0x8DC26F, 0x6FA552, 0xAAD88A),
            Forest => l(0x7BB862, 0x3B8248, 0x7CC77A),
            Hill => l(0x9EC46C, 0x7FA14C, 0xD2DB8A),
            Mountain => l(0xA6B07C, 0x6C6588, 0xB8B2CC),
            Town | City => l(0x92C472, 0xE2574C, 0xFFF1D6),
            Fort => l(0x93BF6E, 0xA39C8E, 0xD8D2C4),
            Swamp => l(0x86AA78, 0x5B8A5A, 0x6BB3B0),
            Water => l(0x5BB7D6, 0x3E9BC0, 0xEAF8FF),
        },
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

// ------------------------------------------------------------------ terrain pieces

fn tuft(img: &mut RgbaImage, x: f32, y: f32, s: f32, c: C) {
    stroke(img, (x, y), (x - s * 0.5, y - s), (s * 0.28).max(1.0), c, 1.0);
    stroke(img, (x, y), (x, y - s * 1.2), (s * 0.28).max(1.0), c, 1.0);
    stroke(img, (x, y), (x + s * 0.5, y - s), (s * 0.28).max(1.0), c, 1.0);
}

fn flower(img: &mut RgbaImage, x: f32, y: f32, s: f32, petals: C) {
    for k in 0..5 {
        let a = k as f32 * 1.2566;
        disc(img, x + a.cos() * s * 0.6, y + a.sin() * s * 0.6, s * 0.45, petals, 1.0);
    }
    disc(img, x, y, s * 0.4, GOLD, 1.0);
}

fn lollipop_tree(img: &mut RgbaImage, x: f32, y: f32, s: f32, lk: &Look, o: f32) {
    ellipse(img, x + s * 0.2, y + s * 1.05, s * 0.8, s * 0.25, OUT, 0.25);
    oline(img, (x, y + s * 0.2), (x, y + s * 1.0), s * 0.3, WOOD, o);
    odisc(img, x, y, s, lk.dark, o);
    disc(img, x - s * 0.15, y - s * 0.15, s * 0.78, mix(lk.dark, lk.light, 0.55), 1.0);
    disc(img, x - s * 0.38, y - s * 0.4, s * 0.25, mix(lk.light, WHITE, 0.4), 1.0);
}

fn pine(img: &mut RgbaImage, x: f32, y: f32, s: f32, lk: &Look, o: f32) {
    oline(img, (x, y + s * 0.6), (x, y + s * 1.0), s * 0.28, WOOD, o);
    for (k, w) in [(0.0f32, 0.9f32), (-0.45, 0.7), (-0.85, 0.5)] {
        let by = y + s * 0.65 + k * s;
        opoly(img, &[(x, by - s * 0.75), (x + w * s, by), (x - w * s, by)], lk.dark, o);
        polygon(img, &[(x, by - s * 0.75), (x, by), (x - w * s * 0.9, by - 1.0)], mix(lk.dark, lk.light, 0.45), 1.0);
    }
}

fn palm(img: &mut RgbaImage, x: f32, y: f32, s: f32, o: f32) {
    oline(img, (x, y + s), (x + s * 0.25, y - s * 0.3), s * 0.22, WOOD_L, o);
    let top = (x + s * 0.25, y - s * 0.35);
    for (dx, dy) in [(-1.0f32, 0.15f32), (1.0, 0.2), (-0.65, -0.45), (0.7, -0.4)] {
        oline(img, top, (top.0 + dx * s * 0.8, top.1 + dy * s * 0.6), s * 0.24, [0x5F, 0xA8, 0x5A], o);
    }
    odisc(img, top.0 - s * 0.08, top.1 + s * 0.12, s * 0.12, WOOD, o * 0.6);
    odisc(img, top.0 + s * 0.12, top.1 + s * 0.14, s * 0.12, WOOD, o * 0.6);
}

fn cactus(img: &mut RgbaImage, x: f32, y: f32, s: f32, o: f32) {
    let g = [0x6F, 0xB0, 0x60];
    oline(img, (x, y + s), (x, y - s * 0.6), s * 0.36, g, o);
    oline(img, (x - s * 0.18, y), (x - s * 0.5, y - s * 0.05), s * 0.22, g, o);
    oline(img, (x - s * 0.5, y), (x - s * 0.5, y - s * 0.4), s * 0.22, g, o);
    oline(img, (x + s * 0.18, y + s * 0.2), (x + s * 0.45, y + s * 0.15), s * 0.22, g, o);
    oline(img, (x + s * 0.45, y + s * 0.2), (x + s * 0.45, y - s * 0.2), s * 0.22, g, o);
    disc(img, x, y - s * 0.72, s * 0.12, [0xF2, 0x7C, 0xB0], 1.0);
}

fn mushroom(img: &mut RgbaImage, x: f32, y: f32, s: f32, o: f32) {
    orect(img, x - s * 0.18, y - s * 0.2, s * 0.36, s * 0.5, [0xFF, 0xF4, 0xE0], o);
    let cap: Vec<(f32, f32)> = (0..=10)
        .map(|k| {
            let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 10.0;
            (x + a.cos() * s * 0.6, y - s * 0.2 + a.sin() * s * 0.5)
        })
        .collect();
    opoly(img, &cap, [0xE2, 0x4B, 0x3C], o);
    disc(img, x - s * 0.22, y - s * 0.45, s * 0.09, WHITE, 1.0);
    disc(img, x + s * 0.18, y - s * 0.38, s * 0.08, WHITE, 1.0);
}

fn house(img: &mut RgbaImage, x: f32, y: f32, w: f32, roof: C, o: f32, dome: bool) {
    let h = w * 0.7;
    ellipse(img, x + w * 0.5, y + h + 1.0, w * 0.6, w * 0.12, OUT, 0.22);
    orect(img, x, y, w, h, [0xFF, 0xF1, 0xD6], o);
    if dome {
        let pts: Vec<(f32, f32)> = (0..=10)
            .map(|k| {
                let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 10.0;
                (x + w * 0.5 + a.cos() * w * 0.4, y + a.sin() * w * 0.4)
            })
            .collect();
        opoly(img, &pts, roof, o);
    } else {
        opoly(img, &[(x - w * 0.12, y), (x + w * 0.5, y - w * 0.55), (x + w * 1.12, y)], roof, o);
    }
    orect(img, x + w * 0.4, y + h * 0.45, w * 0.22, h * 0.55, WOOD, o * 0.6);
    rect(img, (x + w * 0.12) as i32, (y + h * 0.2) as i32, (w * 0.18).max(2.0) as i32, (w * 0.18).max(2.0) as i32, GOLD_L, 1.0);
    rect(img, (x + w * 0.7) as i32, (y + h * 0.2) as i32, (w * 0.18).max(2.0) as i32, (w * 0.18).max(2.0) as i32, GOLD_L, 1.0);
}

#[allow(clippy::too_many_arguments)]
fn tower(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, stone: C, roof: Option<C>, o: f32) {
    orect(img, x, y, w, h, stone, o);
    match roof {
        Some(rc) => opoly(img, &[(x - w * 0.15, y), (x + w * 0.5, y - w * 0.9), (x + w * 1.15, y)], rc, o),
        None => {
            let n = 3;
            let cw = w / (2 * n - 1) as f32;
            for k in 0..n {
                orect(img, x + k as f32 * 2.0 * cw, y - cw * 0.9, cw, cw * 0.9, stone, o);
            }
        }
    }
    rect(img, (x + w * 0.35) as i32, (y + h * 0.25) as i32, (w * 0.3).max(2.0) as i32, (h * 0.22).max(2.0) as i32, OUT, 1.0);
}

fn flag(img: &mut RgbaImage, x: f32, y: f32, s: f32, c: C, o: f32) {
    oline(img, (x, y), (x, y - s), (s * 0.08).max(1.0), WOOD, o * 0.6);
    opoly(img, &[(x, y - s), (x + s * 0.6, y - s * 0.82), (x, y - s * 0.62)], c, o * 0.8);
}

fn cloud(img: &mut RgbaImage, x: f32, y: f32, s: f32, c: C) {
    for (dx, dy, rr) in [(-0.55f32, 0.1f32, 0.45f32), (0.0, -0.15, 0.6), (0.55, 0.05, 0.5), (0.2, 0.25, 0.45), (-0.25, 0.28, 0.4)] {
        disc(img, x + dx * s, y + dy * s, rr * s, c, 1.0);
    }
}

fn wave(img: &mut RgbaImage, x: f32, y: f32, s: f32, c: C) {
    let n = 6;
    for i in 0..n {
        let t0 = i as f32 / n as f32;
        let t1 = (i + 1) as f32 / n as f32;
        let f = |t: f32| (x - s + t * 2.0 * s, y - (t * std::f32::consts::PI).sin() * s * 0.45);
        stroke(img, f(t0), f(t1), (s * 0.18).max(1.0), c, 1.0);
    }
}

fn edge_point(cx: f32, cy: f32, r: f32, dir: usize, along: f32, inset: f32) -> (f32, f32) {
    let e = DIR_EDGE[dir];
    let (a, b) = (vertex(cx, cy, r, e), vertex(cx, cy, r, (e + 1) % 6));
    let p = (a.0 + (b.0 - a.0) * along, a.1 + (b.1 - a.1) * along);
    (p.0 + (cx - p.0) * inset, p.1 + (cy - p.1) * inset)
}

// ------------------------------------------------------------------ terrain painting

#[allow(clippy::too_many_arguments)]
fn ribbon(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, links: &[usize], w: f32, edge: C, fill: C, o: f32) {
    let ends: Vec<(f32, f32)> = if links.is_empty() {
        vec![edge_mid(cx, cy, r, 3), edge_mid(cx, cy, r, 0)]
    } else {
        links.iter().map(|&d| edge_mid(cx, cy, r * 1.04, d)).collect()
    };
    for e in &ends {
        stroke(img, (cx, cy), *e, w + 2.0 * o + r * 0.08, edge, 1.0);
    }
    for e in &ends {
        stroke(img, (cx, cy), *e, w, fill, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_symbols(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, env: &HexEnv, lk: &Look) {
    use TerrainType::*;
    let (fx, fy) = (cx as f32, cy as f32);
    let o = ow(r);
    let theme = env.theme;
    let space = theme == CampaignTheme::Space;
    let desert = theme == CampaignTheme::Desert;
    let v = env.variant;
    let hex = env.hex;
    let pts = |n: usize, spread: f32, gap: f32| scatter_seeded(hex, v * 13 + 1, n, spread, r, gap);
    match env.terrain {
        Clear | Road | River | Bridge => {
            if space {
                for (i, (px, py)) in pts(5, 0.7, 0.22).into_iter().enumerate() {
                    if i % 2 == 0 {
                        twinkle(img, fx + px, fy + py, r * 0.06, lk.light);
                    } else {
                        disc(img, fx + px, fy + py, 1.0, WHITE, 0.9);
                    }
                }
                if v == 3 && env.terrain == Clear {
                    odisc(img, fx + r * 0.25, fy - r * 0.2, r * 0.14, [0xF2, 0x9A, 0x8C], o);
                    oell(img, fx + r * 0.25, fy - r * 0.2, r * 0.28, r * 0.06, [0xFF, 0xD0, 0x8A], o * 0.6);
                    disc(img, fx + r * 0.25, fy - r * 0.2, r * 0.14, [0xF2, 0x9A, 0x8C], 1.0);
                }
                return;
            }
            for (px, py) in pts(5, 0.68, 0.22) {
                if desert {
                    stroke(img, (fx + px - r * 0.1, fy + py), (fx + px + r * 0.1, fy + py - r * 0.03), (r * 0.03).max(1.0), lk.dark, 0.8);
                } else {
                    tuft(img, fx + px, fy + py, r * 0.07, lk.dark);
                }
            }
            if env.terrain != Clear {
                return;
            }
            match (desert, v) {
                (false, 1) => {
                    let colors = [[0xF2, 0x7C, 0xB0], WHITE, [0x9B, 0x7B, 0xE0], GOLD_L];
                    for (i, (px, py)) in scatter_seeded(hex, 777, 5, 0.6, r, 0.2).into_iter().enumerate() {
                        flower(img, fx + px, fy + py, r * 0.06, colors[i % colors.len()]);
                    }
                }
                (false, 2) if hash(hex.col, hex.row, 61).is_multiple_of(3) => mushroom(img, fx + r * 0.22, fy + r * 0.1, r * 0.2, o),
                (false, 3) | (true, 1) => {
                    for (px, py) in scatter_seeded(hex, 909, 3, 0.5, r, 0.3) {
                        oell(img, fx + px, fy + py, r * 0.08, r * 0.055, [0xC8, 0xC2, 0xB8], o * 0.8);
                    }
                }
                (true, 2) => cactus(img, fx + r * 0.15, fy + r * 0.05, r * 0.3, o),
                (true, 3) => {
                    for k in 0..3 {
                        let y = fy - r * 0.15 + k as f32 * r * 0.18;
                        wave(img, fx - r * 0.05 + k as f32 * r * 0.1, y, r * 0.22, lk.dark);
                    }
                }
                _ => {}
            }
        }
        Forest => {
            if space {
                for (px, py) in pts(5, 0.6, 0.28) {
                    let s = r * (0.1 + h01(px as i32, py as i32, 3) * 0.06);
                    odisc(img, fx + px, fy + py, s, lk.dark, o);
                    disc(img, fx + px - s * 0.3, fy + py - s * 0.3, s * 0.4, lk.light, 1.0);
                    disc(img, fx + px + s * 0.25, fy + py + s * 0.1, s * 0.22, mix(lk.dark, OUT, 0.3), 1.0);
                }
            } else if desert {
                // Oasis variants: pond with two palms, a palm grove, palms with shrubs, a reedy pool.
                let pond = |img: &mut RgbaImage, x: f32, y: f32, w: f32| {
                    oell(img, x, y, w, w * 0.42, WATER, o);
                    stroke(img, (x - w * 0.5, y - w * 0.05), (x - w * 0.05, y - w * 0.05), 1.5, WATER_L, 1.0);
                };
                match v {
                    0 => {
                        pond(img, fx, fy + r * 0.2, r * 0.36);
                        palm(img, fx - r * 0.28, fy - r * 0.15, r * 0.32, o);
                        palm(img, fx + r * 0.25, fy - r * 0.25, r * 0.28, o);
                    }
                    1 => {
                        for (px, py) in pts(3, 0.45, 0.35) {
                            palm(img, fx + px, fy + py - r * 0.1, r * 0.28, o);
                        }
                    }
                    2 => {
                        palm(img, fx - r * 0.1, fy - r * 0.2, r * 0.34, o);
                        for (px, py) in scatter_seeded(hex, 4242, 3, 0.5, r, 0.3) {
                            odisc(img, fx + px, fy + py + r * 0.15, r * 0.07, [0x7F, 0xB8, 0x62], o * 0.7);
                        }
                    }
                    _ => {
                        pond(img, fx - r * 0.05, fy + r * 0.1, r * 0.42);
                        for k in -2..=2 {
                            let xx = fx + r * 0.32 + k as f32 * r * 0.04;
                            stroke(img, (xx, fy + r * 0.12), (xx + k as f32 * r * 0.02, fy - r * 0.08), (r * 0.025).max(1.0), [0x5F, 0x7A, 0x3A], 1.0);
                        }
                        palm(img, fx - r * 0.35, fy - r * 0.25, r * 0.26, o);
                    }
                }
            } else {
                let n = if v == 0 { 6 } else { 5 };
                for (i, (px, py)) in pts(n, 0.6, 0.27).into_iter().enumerate() {
                    let s = r * (0.14 + h01(hex.col + i as i32, hex.row, 2) * 0.04);
                    if v == 3 || (v == 2 && i % 2 == 0) {
                        pine(img, fx + px, fy + py - s * 0.3, s, lk, o);
                    } else {
                        lollipop_tree(img, fx + px, fy + py - s * 0.4, s, lk, o);
                    }
                }
            }
        }
        Hill => {
            if space {
                for (px, py) in pts(4, 0.45, 0.25) {
                    disc(img, fx + px, fy + py, r * 0.24, lk.dark, 0.45);
                    disc(img, fx + px - r * 0.05, fy + py - r * 0.05, r * 0.14, lk.light, 0.5);
                }
                return;
            }
            let mounds: &[(f32, f32, f32)] = match v {
                0 => &[(-0.05, 0.25, 0.48)],
                1 => &[(-0.25, 0.28, 0.36), (0.22, 0.2, 0.32)],
                2 => &[(0.0, 0.26, 0.5)],
                _ => &[(-0.3, 0.3, 0.28), (0.05, 0.22, 0.36), (0.33, 0.32, 0.24)],
            };
            for &(ox, oy, rr) in mounds {
                let (mx, my, w) = (fx + ox * r, fy + oy * r, rr * r);
                let pts: Vec<(f32, f32)> = (0..=14)
                    .map(|k| {
                        let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 14.0;
                        (mx + a.cos() * w, my + a.sin() * w * 0.75)
                    })
                    .collect();
                opoly(img, &pts, lk.dark, o);
                let hi: Vec<(f32, f32)> = (0..=10)
                    .map(|k| {
                        let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 14.0;
                        (mx - w * 0.08 + a.cos() * w * 0.78, my - 1.0 + a.sin() * w * 0.6)
                    })
                    .collect();
                polygon(img, &hi, lk.light, 1.0);
                if !desert {
                    tuft(img, mx + w * 0.3, my - w * 0.2, r * 0.05, mix(lk.dark, OUT, 0.25));
                }
            }
            if v == 2 && !desert {
                lollipop_tree(img, fx + r * 0.05, fy - r * 0.2, r * 0.11, &look(Forest, theme), o);
            }
        }
        Mountain => {
            if space {
                odisc(img, fx, fy, r * 0.3, lk.dark, o);
                disc(img, fx - r * 0.08, fy - r * 0.08, r * 0.2, lk.light, 1.0);
                oell(img, fx, fy + r * 0.02, r * 0.55, r * 0.1, [0xFF, 0xE2, 0x9A], o * 0.7);
                disc(img, fx, fy - r * 0.02, r * 0.3, lk.dark, 1.0);
                disc(img, fx - r * 0.08, fy - r * 0.1, r * 0.18, lk.light, 1.0);
                return;
            }
            if desert {
                let (top, bot) = (fy - r * 0.32, fy + r * 0.32);
                opoly(img, &[(fx - r * 0.3, top), (fx + r * 0.3, top), (fx + r * 0.55, bot), (fx - r * 0.55, bot)], lk.dark, o);
                for k in 1..3 {
                    let y = top + k as f32 * (bot - top) / 3.0;
                    let half = r * (0.3 + 0.25 * k as f32 / 3.0);
                    stroke(img, (fx - half, y), (fx + half, y), (r * 0.04).max(1.0), lk.light, 1.0);
                }
                return;
            }
            let peaks: &[(f32, f32, f32)] = match v {
                0 => &[(-0.16, 0.72, 0.38), (0.24, 0.52, 0.3)],
                1 => &[(-0.3, 0.5, 0.26), (0.02, 0.78, 0.36), (0.32, 0.46, 0.24)],
                2 => &[(0.0, 0.85, 0.5)],
                _ => &[(-0.28, 0.6, 0.3), (0.22, 0.7, 0.34)],
            };
            for &(ox, h, w) in peaks {
                let (px, base) = (fx + ox * r, fy + r * 0.4);
                let top = (px, base - h * r);
                opoly(img, &[top, (px + w * r, base), (px - w * r, base)], lk.dark, o);
                polygon(img, &[top, (px, base), (px - w * r * 0.95, base - 1.0)], lk.light, 1.0);
                // Wavy snow cap.
                let sy = top.1 + h * r * 0.32;
                let sw = w * r * 0.32;
                opoly(
                    img,
                    &[top, (px + sw, sy), (px + sw * 0.4, sy - h * r * 0.06), (px, sy + h * r * 0.02), (px - sw * 0.45, sy - h * r * 0.06), (px - sw, sy)],
                    WHITE,
                    o * 0.8,
                );
            }
        }
        Town | City => {
            if space {
                let rr = if env.terrain == City { r * 0.36 } else { r * 0.26 };
                oell(img, fx, fy, rr * 1.6, rr * 0.45, lk.dark, o);
                ellipse(img, fx, fy, rr * 1.2, rr * 0.25, lk.base, 1.0);
                odisc(img, fx, fy - rr * 0.2, rr * 0.6, lk.light, o);
                for k in 0..5 {
                    let a = k as f32 * 1.2566;
                    disc(img, fx + a.cos() * rr * 1.3, fy + a.sin() * rr * 0.36, 1.5, GOLD_L, 1.0);
                }
                return;
            }
            let roofs = [lk.dark, [0x5B, 0x8B, 0xD9], [0xF0, 0xA0, 0x4B], [0x9B, 0x6B, 0xC8]];
            let w = r * 0.28;
            let layout: &[(f32, f32)] = if env.terrain == City {
                &[(-0.5, -0.05), (-0.18, -0.3), (0.18, -0.2), (-0.32, 0.28), (0.12, 0.25)]
            } else {
                match v {
                    0 => &[(-0.42, 0.0), (0.05, -0.22), (0.1, 0.28)],
                    1 => &[(-0.45, 0.1), (-0.12, 0.1), (0.22, 0.1)],
                    2 => &[(-0.35, -0.15), (0.15, 0.2)],
                    _ => &[(-0.4, -0.2), (0.1, -0.25), (-0.25, 0.25), (0.25, 0.2)],
                }
            };
            for (i, &(ox, oy)) in layout.iter().enumerate() {
                house(img, fx + ox * r, fy + oy * r, w, roofs[(i + v as usize) % roofs.len()], o, desert || env.era == ArtEra::SciFi);
            }
            if env.terrain == City || v == 2 {
                let (tx, ty) = (fx + r * 0.32, fy - r * 0.42);
                tower(img, tx, ty, r * 0.16, r * 0.42, [0xE8, 0xE0, 0xD0], Some(roofs[1]), o);
                flag(img, tx + r * 0.08, ty - r * 0.12, r * 0.22, GOLD, o);
            }
        }
        Fort => {
            let stone = if desert { [0xF4, 0xD9, 0xA0] } else if space { lk.dark } else { lk.light };
            let (x0, y0, w, h) = (fx - r * 0.42, fy - r * 0.08, r * 0.84, r * 0.4);
            orect(img, x0, y0, w, h, stone, o);
            let n = 5;
            let cw = w / (2 * n - 1) as f32;
            for k in 0..n {
                orect(img, x0 + k as f32 * 2.0 * cw, y0 - cw * 0.8, cw, cw * 0.8, stone, o);
            }
            tower(img, x0 - r * 0.06, y0 - r * 0.32, r * 0.2, r * 0.72, stone, None, o);
            tower(img, x0 + w - r * 0.14, y0 - r * 0.32, r * 0.2, r * 0.72, stone, None, o);
            let gate: Vec<(f32, f32)> = (0..=8)
                .map(|k| {
                    let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 8.0;
                    (fx + a.cos() * r * 0.1, y0 + h - r * 0.12 + a.sin() * r * 0.12)
                })
                .chain([(fx + r * 0.1, y0 + h), (fx - r * 0.1, y0 + h)])
                .collect();
            opoly(img, &gate, WOOD, o * 0.7);
            flag(img, x0 + r * 0.04, y0 - r * 0.38, r * 0.25, [0xE2, 0x57, 0x4C], o);
        }
        Swamp => {
            if space {
                for (px, py) in pts(4, 0.5, 0.25) {
                    disc(img, fx + px, fy + py, r * 0.2, lk.dark, 0.35);
                    disc(img, fx + px, fy + py, r * 0.1, lk.light, 0.4);
                }
                return;
            }
            for (i, (px, py)) in pts(4, 0.55, 0.3).into_iter().enumerate() {
                let (x, y) = (fx + px, fy + py);
                if i % 2 == 0 {
                    oell(img, x, y, r * 0.2, r * 0.09, lk.light, o * 0.7);
                    if !desert {
                        disc(img, x + r * 0.06, y, r * 0.05, [0x5F, 0xA8, 0x5A], 1.0);
                    }
                } else {
                    for k in -1..=1 {
                        let xx = x + k as f32 * r * 0.06;
                        stroke(img, (xx, y + r * 0.08), (xx + k as f32 * r * 0.02, y - r * 0.15), (r * 0.025).max(1.0), [0x5F, 0x7A, 0x3A], 1.0);
                        oell(img, xx + k as f32 * r * 0.02, y - r * 0.15, r * 0.025, r * 0.05, WOOD, o * 0.4);
                    }
                }
            }
        }
        Water => {
            if space {
                for (px, py) in pts(3, 0.6, 0.3) {
                    disc(img, fx + px, fy + py, 1.0, lk.light, 0.8);
                }
                return;
            }
            for (px, py) in pts(3, 0.55, 0.3) {
                wave(img, fx + px, fy + py, r * 0.11, lk.light);
            }
            if v == 2 {
                // A little fish leaping.
                let (x, y) = (fx + r * 0.1, fy - r * 0.05);
                oell(img, x, y, r * 0.11, r * 0.06, [0xF0, 0xA0, 0x4B], o * 0.7);
                opoly(img, &[(x + r * 0.1, y), (x + r * 0.2, y - r * 0.07), (x + r * 0.2, y + r * 0.07)], [0xF0, 0xA0, 0x4B], o * 0.7);
                disc(img, x - r * 0.05, y - r * 0.01, 1.2, OUT, 1.0);
            }
        }
        Airfield => {
            let (w, h) = (r * 1.1, r * 0.22);
            let pts = [(fx - w / 2.0, fy + r * 0.02), (fx + w / 2.0, fy + r * 0.02), (fx + w / 2.0, fy + r * 0.02 + h), (fx - w / 2.0, fy + r * 0.02 + h)];
            opoly(img, &pts, [0xB8, 0xB8, 0xB0], o);
            let dash = (r * 0.1).max(2.0);
            let mut x = fx - w / 2.0 + r * 0.08;
            while x < fx + w / 2.0 - r * 0.12 {
                rect(img, x as i32, (fy + r * 0.02 + h / 2.0) as i32, dash as i32, 2, WHITE, 1.0);
                x += dash * 2.0;
            }
            let hangar: Vec<(f32, f32)> = (0..=10)
                .map(|k| {
                    let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 10.0;
                    (fx - r * 0.25 + a.cos() * r * 0.2, fy - r * 0.12 + a.sin() * r * 0.18)
                })
                .collect();
            opoly(img, &hangar, [0x9A, 0xA8, 0xB8], o);
            flag(img, fx + r * 0.3, fy - r * 0.05, r * 0.25, [0xF0, 0xA0, 0x4B], o);
        }
    }
}

fn edge_details(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, env: &HexEnv) {
    if env.terrain == TerrainType::Water || env.theme == CampaignTheme::Space {
        return;
    }
    let o = ow(r);
    for dir in 0..6 {
        let Some(nt) = env.nbs[dir] else { continue };
        if nt == env.terrain {
            continue;
        }
        let seed = hash(env.hex.col * 7 + dir as i32, env.hex.row, 31);
        let along = 0.3 + (seed % 40) as f32 / 100.0;
        let p = edge_point(cx, cy, r, dir, along, 0.15);
        match nt {
            TerrainType::Forest if !matches!(env.terrain, TerrainType::Town | TerrainType::City | TerrainType::Fort) => {
                if env.theme == CampaignTheme::Desert {
                    cactus(img, p.0, p.1, r * 0.12, o * 0.8);
                } else {
                    // A round bush spilling out of the neighbouring wood.
                    let lk = look(TerrainType::Forest, env.theme);
                    odisc(img, p.0, p.1, r * 0.07, lk.dark, o * 0.8);
                    disc(img, p.0 - r * 0.02, p.1 - r * 0.02, r * 0.035, lk.light, 1.0);
                }
            }
            TerrainType::Mountain | TerrainType::Hill => {
                oell(img, p.0, p.1, r * 0.05, r * 0.035, [0xC8, 0xC2, 0xB8], o * 0.7);
            }
            TerrainType::Swamp => {
                stroke(img, (p.0, p.1 + r * 0.04), (p.0, p.1 - r * 0.08), (r * 0.025).max(1.0), [0x5F, 0x7A, 0x3A], 1.0);
            }
            _ => {}
        }
    }
}

// ------------------------------------------------------------------ characters

#[derive(Clone, Copy, PartialEq)]
enum Hat {
    Crest,
    Shako,
    Bearskin,
    Steel,
    Cap,
    Visor,
    Hood,
    Pointed,
    Crown,
    Band,
    Horned,
}

#[derive(Clone, Copy, PartialEq)]
enum Gear {
    SpearShield,
    Bow,
    Musket,
    Rifle,
    Blaster,
    SwordShield,
    Shovel,
    Pick,
    Axe,
    Wrench,
    Sabre,
}

/// Chibi figure standing with feet at (x, fy), total height ≈ `s`.
#[allow(clippy::too_many_arguments)]
fn figure(img: &mut RgbaImage, x: f32, fy: f32, s: f32, team: C, hat: Hat, gear: Gear, beard: bool, cape: bool) {
    let o = (s / 26.0).max(1.0);
    let hr = s * 0.24;
    let head = (x, fy - s * 0.66);
    if cape {
        opoly(img, &[(x - s * 0.2, fy - s * 0.48), (x + s * 0.2, fy - s * 0.48), (x + s * 0.28, fy - s * 0.08), (x - s * 0.28, fy - s * 0.08)], shade(team, 0.7), o);
    }
    // Legs and body.
    orect(img, x - s * 0.15, fy - s * 0.2, s * 0.12, s * 0.2, shade(team, 0.55), o);
    orect(img, x + s * 0.03, fy - s * 0.2, s * 0.12, s * 0.2, shade(team, 0.55), o);
    orect(img, x - s * 0.19, fy - s * 0.47, s * 0.38, s * 0.3, team, o);
    rect(img, (x - s * 0.19) as i32, (fy - s * 0.24) as i32, (s * 0.38) as i32, (s * 0.04).max(1.0) as i32, OUT, 0.6);
    // Weapon arm (right) and shield arm (left).
    let hand = (x + s * 0.27, fy - s * 0.32);
    match gear {
        Gear::SpearShield => {
            oline(img, (hand.0, fy - s * 0.02), (hand.0, fy - s * 1.0), (s * 0.05).max(1.0), WOOD, o);
            opoly(img, &[(hand.0, fy - s * 1.12), (hand.0 + s * 0.06, fy - s * 0.98), (hand.0 - s * 0.06, fy - s * 0.98)], STEEL, o * 0.7);
        }
        Gear::Musket | Gear::Rifle => {
            oline(img, (hand.0 - s * 0.02, fy - s * 0.12), (hand.0 + s * 0.06, fy - s * 0.95), (s * 0.06).max(1.0), WOOD, o);
            if gear == Gear::Musket {
                stroke(img, (hand.0 + s * 0.06, fy - s * 0.95), (hand.0 + s * 0.07, fy - s * 1.1), 1.0, STEEL, 1.0);
            }
        }
        Gear::Blaster => {
            orect(img, hand.0 - s * 0.04, hand.1 - s * 0.08, s * 0.26, s * 0.1, STEEL_D, o * 0.8);
            disc(img, hand.0 + s * 0.22, hand.1 - s * 0.03, s * 0.03, [0x6C, 0xE0, 0xFF], 1.0);
        }
        Gear::SwordShield | Gear::Sabre => {
            oline(img, (hand.0, hand.1), (hand.0 + s * 0.12, hand.1 - s * 0.45), (s * 0.06).max(1.0), STEEL, o);
            stroke(img, (hand.0 - s * 0.06, hand.1 - s * 0.03), (hand.0 + s * 0.08, hand.1 - s * 0.06), (s * 0.04).max(1.0), GOLD, 1.0);
        }
        Gear::Bow => {
            for k in 0..8 {
                let a0 = -1.2 + k as f32 * 0.3;
                let a1 = a0 + 0.3;
                let p = |a: f32| (hand.0 + a.cos() * s * 0.16 - s * 0.1, hand.1 + a.sin() * s * 0.32 - s * 0.05);
                stroke(img, p(a0), p(a1), (s * 0.05).max(1.0), WOOD, 1.0);
            }
            stroke(img, (hand.0 - s * 0.05, hand.1 - s * 0.38), (hand.0 - s * 0.05, hand.1 + s * 0.27), 1.0, WHITE, 1.0);
        }
        Gear::Shovel | Gear::Pick | Gear::Axe | Gear::Wrench => {
            oline(img, (hand.0, fy - s * 0.05), (hand.0 + s * 0.05, fy - s * 0.8), (s * 0.05).max(1.0), WOOD, o);
            let tip = (hand.0 + s * 0.05, fy - s * 0.8);
            match gear {
                Gear::Shovel => oell(img, tip.0, tip.1 - s * 0.05, s * 0.07, s * 0.1, STEEL, o * 0.7),
                Gear::Pick => oline(img, (tip.0 - s * 0.14, tip.1 + s * 0.03), (tip.0 + s * 0.14, tip.1 - s * 0.02), (s * 0.05).max(1.0), STEEL, o * 0.7),
                Gear::Axe => opoly(img, &[(tip.0, tip.1), (tip.0 + s * 0.18, tip.1 - s * 0.08), (tip.0 + s * 0.18, tip.1 + s * 0.14), (tip.0, tip.1 + s * 0.1)], STEEL, o * 0.7),
                _ => odisc(img, tip.0, tip.1, s * 0.06, STEEL, o * 0.7),
            }
        }
    }
    odisc(img, hand.0, hand.1, s * 0.06, SKIN, o * 0.7);
    if matches!(gear, Gear::SpearShield | Gear::SwordShield) {
        let sx = x - s * 0.26;
        oell(img, sx, fy - s * 0.32, s * 0.15, s * 0.2, if gear == Gear::SpearShield { [0xC9, 0x3A, 0x32] } else { STEEL }, o);
        odisc(img, sx, fy - s * 0.32, s * 0.04, GOLD, o * 0.5);
    } else {
        odisc(img, x - s * 0.24, fy - s * 0.32, s * 0.06, SKIN, o * 0.7);
    }
    // Head and face.
    odisc(img, head.0, head.1, hr, SKIN, o);
    if beard {
        opoly(img, &[(head.0 - hr * 0.9, head.1 + hr * 0.1), (head.0 + hr * 0.9, head.1 + hr * 0.1), (head.0, head.1 + hr * 1.5)], [0xC4, 0x6A, 0x2E], o * 0.8);
    }
    disc(img, head.0 - hr * 0.35, head.1 + hr * 0.05, (hr * 0.13).max(1.0), OUT, 1.0);
    disc(img, head.0 + hr * 0.35, head.1 + hr * 0.05, (hr * 0.13).max(1.0), OUT, 1.0);
    if !beard {
        disc(img, head.0 - hr * 0.55, head.1 + hr * 0.35, hr * 0.16, CHEEK, 0.8);
        disc(img, head.0 + hr * 0.55, head.1 + hr * 0.35, hr * 0.16, CHEEK, 0.8);
        stroke(img, (head.0 - hr * 0.15, head.1 + hr * 0.42), (head.0 + hr * 0.15, head.1 + hr * 0.42), 1.0, OUT, 0.9);
    }
    // Headgear.
    let top = head.1 - hr;
    match hat {
        Hat::Crest => {
            let dome: Vec<(f32, f32)> = (0..=10)
                .map(|k| {
                    let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 10.0;
                    (head.0 + a.cos() * hr * 1.05, head.1 - hr * 0.1 + a.sin() * hr * 1.0)
                })
                .collect();
            opoly(img, &dome, GOLD, o);
            oell(img, head.0, top - hr * 0.2, hr * 0.6, hr * 0.25, [0xD9, 0x3A, 0x32], o * 0.8);
        }
        Hat::Shako | Hat::Bearskin => {
            let h = if hat == Hat::Bearskin { hr * 1.6 } else { hr * 1.1 };
            let c = if hat == Hat::Bearskin { [0x2A, 0x22, 0x20] } else { [0x2E, 0x32, 0x40] };
            orect(img, head.0 - hr * 0.8, head.1 - hr * 0.35 - h, hr * 1.6, h, c, o);
            orect(img, head.0 - hr * 0.95, head.1 - hr * 0.4, hr * 1.9, hr * 0.18, c, o * 0.6);
            odisc(img, head.0, head.1 - hr * 0.35 - h, hr * 0.2, [0xD9, 0x3A, 0x32], o * 0.6);
        }
        Hat::Steel => {
            oell(img, head.0, head.1 - hr * 0.35, hr * 1.25, hr * 0.32, [0x6E, 0x7C, 0x5E], o);
            let dome: Vec<(f32, f32)> = (0..=10)
                .map(|k| {
                    let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 10.0;
                    (head.0 + a.cos() * hr * 0.85, head.1 - hr * 0.35 + a.sin() * hr * 0.8)
                })
                .collect();
            opoly(img, &dome, [0x7A, 0x8A, 0x68], o);
        }
        Hat::Cap => {
            let dome: Vec<(f32, f32)> = (0..=10)
                .map(|k| {
                    let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 10.0;
                    (head.0 + a.cos() * hr * 0.95, head.1 - hr * 0.3 + a.sin() * hr * 0.6)
                })
                .collect();
            opoly(img, &dome, [0x4F, 0x7A, 0x46], o);
            orect(img, head.0, head.1 - hr * 0.4, hr * 1.1, hr * 0.15, [0x3E, 0x5E, 0x38], o * 0.6);
        }
        Hat::Visor => {
            let dome: Vec<(f32, f32)> = (0..=12)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 12.0;
                    (head.0 + a.cos() * hr * 1.18, head.1 - hr * 0.05 + a.sin() * hr * 1.12)
                })
                .collect();
            opoly(img, &dome, [0xF2, 0xF4, 0xF8], o);
            oell(img, head.0, head.1 + hr * 0.05, hr * 0.8, hr * 0.45, [0x3B, 0x4C, 0x70], o * 0.6);
            disc(img, head.0 - hr * 0.3, head.1 - hr * 0.05, hr * 0.15, [0x9F, 0xD8, 0xFF], 1.0);
        }
        Hat::Hood => {
            let hood: Vec<(f32, f32)> = (0..=12)
                .map(|k| {
                    let a = std::f32::consts::PI * 0.85 + k as f32 * std::f32::consts::PI * 1.3 / 12.0;
                    (head.0 + a.cos() * hr * 1.2, head.1 + a.sin() * hr * 1.15)
                })
                .chain([(head.0, top - hr * 0.55)])
                .collect();
            opoly(img, &hood, [0x4E, 0x8A, 0x46], o);
            disc(img, head.0, head.1 + hr * 0.15, hr * 0.7, SKIN, 1.0);
            disc(img, head.0 - hr * 0.3, head.1 + hr * 0.1, (hr * 0.13).max(1.0), OUT, 1.0);
            disc(img, head.0 + hr * 0.3, head.1 + hr * 0.1, (hr * 0.13).max(1.0), OUT, 1.0);
        }
        Hat::Pointed => {
            opoly(img, &[(head.0 - hr * 1.05, head.1 - hr * 0.3), (head.0 + hr * 1.05, head.1 - hr * 0.3), (head.0, top - hr * 0.9)], STEEL, o);
        }
        Hat::Crown => {
            opoly(
                img,
                &[
                    (head.0 - hr * 0.85, head.1 - hr * 0.45),
                    (head.0 + hr * 0.85, head.1 - hr * 0.45),
                    (head.0 + hr * 0.85, top - hr * 0.4),
                    (head.0 + hr * 0.42, top - hr * 0.05),
                    (head.0, top - hr * 0.55),
                    (head.0 - hr * 0.42, top - hr * 0.05),
                    (head.0 - hr * 0.85, top - hr * 0.4),
                ],
                GOLD,
                o,
            );
        }
        Hat::Band => {
            rect(img, (head.0 - hr) as i32, (head.1 - hr * 0.55) as i32, (hr * 2.0) as i32, (hr * 0.3).max(1.0) as i32, [0xD9, 0x3A, 0x32], 1.0);
        }
        Hat::Horned => {
            let dome: Vec<(f32, f32)> = (0..=10)
                .map(|k| {
                    let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 10.0;
                    (head.0 + a.cos() * hr * 1.0, head.1 - hr * 0.25 + a.sin() * hr * 0.85)
                })
                .collect();
            opoly(img, &dome, STEEL, o);
            opoly(img, &[(head.0 - hr * 0.9, head.1 - hr * 0.6), (head.0 - hr * 1.5, top - hr * 0.5), (head.0 - hr * 0.6, head.1 - hr * 0.9)], [0xFF, 0xF4, 0xE0], o * 0.7);
            opoly(img, &[(head.0 + hr * 0.9, head.1 - hr * 0.6), (head.0 + hr * 1.5, top - hr * 0.5), (head.0 + hr * 0.6, head.1 - hr * 0.9)], [0xFF, 0xF4, 0xE0], o * 0.7);
        }
    }
}

fn horse(img: &mut RgbaImage, x: f32, fy: f32, s: f32, coat: C, o: f32) {
    for lx in [-0.32f32, -0.18, 0.18, 0.32] {
        orect(img, x + lx * s, fy - s * 0.28, s * 0.07, s * 0.28, shade(coat, 0.8), o * 0.8);
    }
    oell(img, x, fy - s * 0.36, s * 0.42, s * 0.17, coat, o);
    oline(img, (x + s * 0.34, fy - s * 0.42), (x + s * 0.46, fy - s * 0.62), s * 0.12, coat, o);
    oell(img, x + s * 0.52, fy - s * 0.64, s * 0.12, s * 0.08, coat, o);
    disc(img, x + s * 0.54, fy - s * 0.66, 1.2, OUT, 1.0);
    oline(img, (x - s * 0.4, fy - s * 0.4), (x - s * 0.52, fy - s * 0.25), s * 0.06, shade(coat, 0.6), o * 0.8);
}

fn wheel(img: &mut RgbaImage, x: f32, y: f32, rr: f32, o: f32) {
    odisc(img, x, y, rr, WOOD, o);
    disc(img, x, y, rr * 0.55, WOOD_L, 1.0);
    disc(img, x, y, rr * 0.2, OUT, 1.0);
}

fn ship(img: &mut RgbaImage, x: f32, y: f32, s: f32, era: ArtEra, team: C, carrier: bool) {
    let o = (s / 24.0).max(1.0);
    let hull = if era == ArtEra::Industrial { STEEL_D } else { WOOD };
    opoly(img, &[(x - s * 0.55, y - s * 0.12), (x + s * 0.6, y - s * 0.12), (x + s * 0.42, y + s * 0.14), (x - s * 0.42, y + s * 0.14)], hull, o);
    wave(img, x - s * 0.3, y + s * 0.24, s * 0.16, WATER_L);
    wave(img, x + s * 0.25, y + s * 0.24, s * 0.16, WATER_L);
    if carrier {
        orect(img, x - s * 0.6, y - s * 0.22, s * 1.2, s * 0.1, STEEL, o);
        opoly(img, &[(x - s * 0.1, y - s * 0.3), (x + s * 0.15, y - s * 0.3), (x + s * 0.02, y - s * 0.22)], team, o * 0.7);
        return;
    }
    match era {
        ArtEra::Industrial => {
            orect(img, x - s * 0.25, y - s * 0.34, s * 0.4, s * 0.22, [0xE8, 0xE4, 0xDA], o);
            orect(img, x + s * 0.02, y - s * 0.6, s * 0.12, s * 0.28, team, o);
            disc(img, x + s * 0.1, y - s * 0.72, s * 0.08, [0xD0, 0xD0, 0xD0], 0.9);
            disc(img, x + s * 0.2, y - s * 0.82, s * 0.1, [0xE4, 0xE4, 0xE4], 0.8);
        }
        ArtEra::Ancient => {
            for k in 0..5 {
                let ox = x - s * 0.36 + k as f32 * s * 0.17;
                stroke(img, (ox, y + s * 0.05), (ox - s * 0.08, y + s * 0.26), (s * 0.03).max(1.0), WOOD_L, 1.0);
            }
            oline(img, (x, y - s * 0.12), (x, y - s * 0.75), s * 0.04, WOOD, o);
            orect(img, x - s * 0.26, y - s * 0.7, s * 0.52, s * 0.4, [0xFF, 0xF4, 0xE0], o);
            rect(img, (x - s * 0.26) as i32, (y - s * 0.55) as i32, (s * 0.52) as i32, (s * 0.1) as i32, team, 1.0);
        }
        ArtEra::Fantasy => {
            opoly(img, &[(x + s * 0.55, y - s * 0.12), (x + s * 0.78, y - s * 0.42), (x + s * 0.62, y - s * 0.46), (x + s * 0.5, y - s * 0.2)], [0x6F, 0xB0, 0x60], o);
            disc(img, x + s * 0.7, y - s * 0.42, 1.3, OUT, 1.0);
            oline(img, (x, y - s * 0.12), (x, y - s * 0.75), s * 0.04, WOOD, o);
            orect(img, x - s * 0.24, y - s * 0.72, s * 0.48, s * 0.42, team, o);
        }
        _ => {
            for (mx, h) in [(-0.18f32, 0.75f32), (0.18, 0.62)] {
                oline(img, (x + mx * s, y - s * 0.12), (x + mx * s, y - s * h), s * 0.04, WOOD, o);
                orect(img, x + mx * s - s * 0.16, y - s * h + s * 0.05, s * 0.32, s * (h - 0.32), [0xFF, 0xF4, 0xE0], o);
            }
            flag(img, x + s * 0.18, y - s * 0.62, s * 0.2, team, o);
        }
    }
}

fn spaceship(img: &mut RgbaImage, x: f32, y: f32, s: f32, class: UnitClass, team: C) {
    let o = (s / 24.0).max(1.0);
    let (len, wid) = match class {
        UnitClass::Infantry | UnitClass::Skirmisher => (0.5, 0.18),
        UnitClass::EliteInfantry | UnitClass::Cavalry => (0.6, 0.2),
        UnitClass::Armor | UnitClass::Naval => (0.75, 0.28),
        UnitClass::Artillery => (0.7, 0.24),
        UnitClass::AirFighter | UnitClass::AirBomber => (0.45, 0.16),
        _ => (0.55, 0.22),
    };
    if class == UnitClass::Fortification {
        odisc(img, x, y - s * 0.3, s * 0.32, STEEL, o);
        oell(img, x, y - s * 0.3, s * 0.55, s * 0.12, team, o);
        disc(img, x, y - s * 0.3, s * 0.32, STEEL, 1.0);
        odisc(img, x, y - s * 0.38, s * 0.12, [0x9F, 0xD8, 0xFF], o * 0.7);
        return;
    }
    let body = [0xE8, 0xEC, 0xF2];
    let cy = y - s * 0.3;
    // Flame.
    opoly(img, &[(x - s * len, cy - s * 0.06), (x - s * (len + 0.22), cy), (x - s * len, cy + s * 0.06)], [0xFF, 0xA8, 0x3A], o * 0.6);
    opoly(img, &[(x - s * len, cy - wid * s), (x + s * len * 0.6, cy - wid * s * 0.7), (x + s * len, cy), (x + s * len * 0.6, cy + wid * s * 0.7), (x - s * len, cy + wid * s)], if class == UnitClass::Skirmisher { [0x4A, 0x52, 0x66] } else { body }, o);
    opoly(img, &[(x - s * len * 0.6, cy - wid * s), (x - s * len * 0.1, cy - wid * s * 2.2), (x + s * len * 0.1, cy - wid * s * 0.8)], team, o);
    opoly(img, &[(x - s * len * 0.6, cy + wid * s), (x - s * len * 0.1, cy + wid * s * 2.2), (x + s * len * 0.1, cy + wid * s * 0.8)], team, o);
    odisc(img, x + s * len * 0.35, cy, wid * s * 0.5, [0x9F, 0xD8, 0xFF], o * 0.6);
    if class == UnitClass::Artillery || class == UnitClass::Armor {
        oline(img, (x + s * len * 0.2, cy - wid * s * 0.6), (x + s * len * 1.15, cy - wid * s * 0.6), s * 0.05, STEEL_D, o);
    }
    if class == UnitClass::AntiAir {
        oell(img, x, cy - wid * s * 1.4, s * 0.14, s * 0.06, STEEL, o);
    }
}

fn airplane(img: &mut RgbaImage, x: f32, y: f32, s: f32, era: ArtEra, team: C, bomber: bool) {
    let o = (s / 24.0).max(1.0);
    let cy = y - s * 0.45;
    match era {
        ArtEra::Ancient | ArtEra::Gunpowder => {
            // Hot-air balloon (bomber: a bigger one with sandbags).
            let rr = s * if bomber { 0.36 } else { 0.3 };
            odisc(img, x, cy - s * 0.1, rr, team, o);
            for k in [-1.0f32, 0.0, 1.0] {
                stroke(img, (x + k * rr * 0.55, cy - s * 0.1 - rr * 0.8), (x + k * rr * 0.55, cy - s * 0.1 + rr * 0.8), (s * 0.04).max(1.0), WHITE, 0.6);
            }
            stroke(img, (x - rr * 0.6, cy + rr * 0.6), (x - s * 0.1, cy + s * 0.35), 1.0, OUT, 1.0);
            stroke(img, (x + rr * 0.6, cy + rr * 0.6), (x + s * 0.1, cy + s * 0.35), 1.0, OUT, 1.0);
            orect(img, x - s * 0.12, cy + s * 0.33, s * 0.24, s * 0.16, WOOD_L, o);
        }
        ArtEra::Fantasy => {
            // Great eagle (bomber: a small friendly dragon).
            let body = if bomber { [0x6F, 0xB0, 0x60] } else { [0x9A, 0x66, 0x3E] };
            opoly(img, &[(x - s * 0.05, cy), (x - s * 0.6, cy - s * 0.3), (x - s * 0.45, cy + s * 0.05)], shade(body, 0.85), o);
            opoly(img, &[(x + s * 0.05, cy), (x + s * 0.6, cy - s * 0.3), (x + s * 0.45, cy + s * 0.05)], shade(body, 0.85), o);
            oell(img, x, cy, s * 0.14, s * 0.24, body, o);
            odisc(img, x, cy - s * 0.26, s * 0.1, if bomber { body } else { WHITE }, o);
            opoly(img, &[(x - s * 0.03, cy - s * 0.24), (x + s * 0.03, cy - s * 0.24), (x, cy - s * 0.14)], GOLD, o * 0.5);
            disc(img, x - s * 0.04, cy - s * 0.28, 1.2, OUT, 1.0);
            if bomber {
                opoly(img, &[(x - s * 0.06, cy - s * 0.34), (x - s * 0.02, cy - s * 0.44), (x, cy - s * 0.34)], GOLD, o * 0.5);
            }
        }
        ArtEra::SciFi => spaceship(img, x, y, s, if bomber { UnitClass::AirBomber } else { UnitClass::AirFighter }, team),
        ArtEra::Industrial => {
            if bomber {
                // Zeppelin.
                oell(img, x, cy, s * 0.6, s * 0.2, [0xC8, 0xCC, 0xD2], o);
                opoly(img, &[(x - s * 0.55, cy), (x - s * 0.72, cy - s * 0.15), (x - s * 0.72, cy + s * 0.15)], team, o);
                orect(img, x - s * 0.12, cy + s * 0.18, s * 0.24, s * 0.08, team, o * 0.7);
            } else {
                // Biplane in profile: tail fin, fuselage, two wings on struts, propeller, pilot.
                let wing = mix(team, WHITE, 0.25);
                opoly(img, &[(x - s * 0.5, cy + s * 0.02), (x - s * 0.58, cy - s * 0.2), (x - s * 0.4, cy - s * 0.02)], team, o);
                orect(img, x - s * 0.12, cy - s * 0.26, s * 0.42, s * 0.06, wing, o);
                stroke(img, (x - s * 0.06, cy - s * 0.2), (x - s * 0.02, cy + s * 0.08), (s * 0.025).max(1.0), OUT, 1.0);
                stroke(img, (x + s * 0.22, cy - s * 0.2), (x + s * 0.24, cy + s * 0.08), (s * 0.025).max(1.0), OUT, 1.0);
                let body: Vec<(f32, f32)> = vec![(x - s * 0.52, cy - s * 0.02), (x + s * 0.3, cy - s * 0.1), (x + s * 0.42, cy - s * 0.02), (x + s * 0.42, cy + s * 0.08), (x + s * 0.3, cy + s * 0.12), (x - s * 0.52, cy + s * 0.04)];
                opoly(img, &body, [0xE8, 0xE0, 0xD0], o);
                rect(img, (x - s * 0.3) as i32, (cy + s * 0.0) as i32, (s * 0.5) as i32, (s * 0.04).max(1.0) as i32, team, 1.0);
                orect(img, x - s * 0.14, cy + s * 0.08, s * 0.44, s * 0.06, wing, o);
                oell(img, x + s * 0.46, cy + s * 0.03, s * 0.03, s * 0.17, [0x7A, 0x6A, 0x5A], o * 0.6);
                odisc(img, x + s * 0.06, cy - s * 0.13, s * 0.07, SKIN, o * 0.6);
                rect(img, (x + s * 0.01) as i32, (cy - s * 0.2) as i32, (s * 0.1) as i32, (s * 0.04).max(1.0) as i32, WOOD, 1.0);
            }
        }
    }
}

/// The character for a unit class, standing with feet at (x, fy), about `s` tall.
#[allow(clippy::too_many_arguments)]
fn character(img: &mut RgbaImage, x: f32, fy: f32, s: f32, ut: &UnitType, era: ArtEra, space: bool, team: C) {
    let o = (s / 26.0).max(1.0);
    let class = ut.class;
    if let Some(fig) = &ut.figure {
        if iconic(img, x, fy, s, fig, team, space) {
            return;
        }
    }
    if space {
        spaceship(img, x, fy, s, class, team);
        return;
    }
    use ArtEra::*;
    if ut.is_engineer {
        let (hat, gear, beard) = match era {
            Ancient => (Hat::Crest, Gear::Pick, false),
            Gunpowder => (Hat::Cap, Gear::Shovel, false),
            Industrial => (Hat::Steel, Gear::Shovel, false),
            SciFi => (Hat::Visor, Gear::Wrench, false),
            Fantasy => (Hat::Horned, Gear::Axe, true),
        };
        figure(img, x, fy, s * if era == Fantasy { 0.85 } else { 1.0 }, team, hat, gear, beard, false);
        return;
    }
    match class {
        UnitClass::Infantry | UnitClass::EliteInfantry | UnitClass::Skirmisher => {
            let elite = class == UnitClass::EliteInfantry;
            let (hat, gear) = match (era, class) {
                (Ancient, UnitClass::Skirmisher) => (Hat::Band, Gear::Bow),
                (Ancient, _) => (Hat::Crest, Gear::SpearShield),
                (Gunpowder, UnitClass::Skirmisher) => (Hat::Cap, Gear::Rifle),
                (Gunpowder, UnitClass::EliteInfantry) => (Hat::Bearskin, Gear::Musket),
                (Gunpowder, _) => (Hat::Shako, Gear::Musket),
                (Industrial, UnitClass::Skirmisher) => (Hat::Cap, Gear::Rifle),
                (Industrial, _) => (Hat::Steel, Gear::Rifle),
                (SciFi, _) => (Hat::Visor, Gear::Blaster),
                (Fantasy, UnitClass::Skirmisher) => (Hat::Hood, Gear::Bow),
                (Fantasy, UnitClass::EliteInfantry) => (Hat::Crown, Gear::SwordShield),
                (Fantasy, _) => (Hat::Pointed, Gear::SwordShield),
            };
            figure(img, x, fy, s, team, hat, gear, false, elite && era != Gunpowder);
        }
        UnitClass::Cavalry => {
            if era == SciFi {
                // Hover bike.
                oell(img, x, fy - s * 0.2, s * 0.45, s * 0.1, STEEL, o);
                disc(img, x - s * 0.3, fy - s * 0.08, s * 0.06, [0x6C, 0xE0, 0xFF], 0.8);
                disc(img, x + s * 0.3, fy - s * 0.08, s * 0.06, [0x6C, 0xE0, 0xFF], 0.8);
                figure(img, x, fy - s * 0.22, s * 0.7, team, Hat::Visor, Gear::Blaster, false, false);
                return;
            }
            let coat = if era == Fantasy { [0xF4, 0xF0, 0xE8] } else { [0x9A, 0x66, 0x3E] };
            horse(img, x - s * 0.05, fy, s, coat, o);
            let (hat, gear) = match era {
                Ancient => (Hat::Crest, Gear::SpearShield),
                Gunpowder => (Hat::Shako, Gear::Sabre),
                Industrial => (Hat::Cap, Gear::Sabre),
                _ => (Hat::Pointed, Gear::SpearShield),
            };
            figure(img, x - s * 0.08, fy - s * 0.38, s * 0.62, team, hat, gear, false, false);
        }
        UnitClass::Armor => match era {
            Ancient => {
                // War elephant with a little rider.
                let grey = [0xA8, 0xA8, 0xB4];
                for lx in [-0.3f32, -0.1, 0.12, 0.3] {
                    orect(img, x + lx * s - s * 0.06, fy - s * 0.3, s * 0.12, s * 0.3, shade(grey, 0.85), o);
                }
                oell(img, x, fy - s * 0.42, s * 0.42, s * 0.25, grey, o);
                odisc(img, x + s * 0.4, fy - s * 0.5, s * 0.2, grey, o);
                oell(img, x + s * 0.3, fy - s * 0.5, s * 0.12, s * 0.17, shade(grey, 0.85), o);
                oline(img, (x + s * 0.55, fy - s * 0.45), (x + s * 0.6, fy - s * 0.15), s * 0.08, grey, o);
                stroke(img, (x + s * 0.47, fy - s * 0.4), (x + s * 0.62, fy - s * 0.35), (s * 0.04).max(1.0), WHITE, 1.0);
                disc(img, x + s * 0.45, fy - s * 0.55, 1.3, OUT, 1.0);
                orect(img, x - s * 0.2, fy - s * 0.74, s * 0.34, s * 0.12, team, o);
            }
            Fantasy => {
                // A big friendly troll.
                let g = [0x8C, 0xA8, 0x7A];
                orect(img, x - s * 0.2, fy - s * 0.25, s * 0.14, s * 0.25, shade(g, 0.8), o);
                orect(img, x + s * 0.06, fy - s * 0.25, s * 0.14, s * 0.25, shade(g, 0.8), o);
                oell(img, x, fy - s * 0.48, s * 0.32, s * 0.28, g, o);
                orect(img, x - s * 0.22, fy - s * 0.42, s * 0.44, s * 0.14, team, o);
                odisc(img, x, fy - s * 0.82, s * 0.2, g, o);
                disc(img, x - s * 0.07, fy - s * 0.84, 1.5, OUT, 1.0);
                disc(img, x + s * 0.07, fy - s * 0.84, 1.5, OUT, 1.0);
                opoly(img, &[(x - s * 0.05, fy - s * 0.74), (x + s * 0.05, fy - s * 0.74), (x, fy - s * 0.68)], WHITE, o * 0.4);
                oline(img, (x + s * 0.32, fy - s * 0.5), (x + s * 0.45, fy - s * 0.95), s * 0.1, WOOD, o);
            }
            _ => {
                // Tank (sci-fi: hover tank).
                let body = if era == SciFi { [0xD8, 0xDE, 0xE8] } else { [0x7E, 0x8C, 0x64] };
                if era == SciFi {
                    oell(img, x, fy - s * 0.12, s * 0.5, s * 0.08, [0x6C, 0xE0, 0xFF], o * 0.6);
                } else {
                    let tr: Vec<(f32, f32)> = vec![(x - s * 0.55, fy - s * 0.3), (x + s * 0.55, fy - s * 0.3), (x + s * 0.45, fy), (x - s * 0.45, fy)];
                    opoly(img, &tr, [0x4A, 0x4A, 0x44], o);
                    for k in 0..5 {
                        odisc(img, x - s * 0.36 + k as f32 * s * 0.18, fy - s * 0.12, s * 0.06, STEEL, o * 0.5);
                    }
                }
                orect(img, x - s * 0.45, fy - s * 0.5, s * 0.9, s * 0.22, body, o);
                rect(img, (x - s * 0.45) as i32, (fy - s * 0.42) as i32, (s * 0.9) as i32, (s * 0.06).max(1.0) as i32, team, 1.0);
                oell(img, x - s * 0.05, fy - s * 0.58, s * 0.22, s * 0.12, body, o);
                oline(img, (x + s * 0.12, fy - s * 0.6), (x + s * 0.6, fy - s * 0.66), s * 0.07, shade(body, 0.75), o);
            }
        },
        UnitClass::Artillery | UnitClass::AntiAir => {
            let up = class == UnitClass::AntiAir;
            match era {
                Ancient | Fantasy => {
                    // Catapult (anti-air: ballista pointed up).
                    orect(img, x - s * 0.4, fy - s * 0.28, s * 0.8, s * 0.12, WOOD_L, o);
                    wheel(img, x - s * 0.28, fy - s * 0.1, s * 0.1, o);
                    wheel(img, x + s * 0.28, fy - s * 0.1, s * 0.1, o);
                    if up {
                        oline(img, (x, fy - s * 0.3), (x + s * 0.2, fy - s * 0.95), s * 0.08, WOOD, o);
                        oline(img, (x - s * 0.18, fy - s * 0.62), (x + s * 0.34, fy - s * 0.78), s * 0.05, WOOD, o);
                    } else {
                        oline(img, (x - s * 0.1, fy - s * 0.3), (x + s * 0.32, fy - s * 0.85), s * 0.07, WOOD, o);
                        odisc(img, x + s * 0.34, fy - s * 0.88, s * 0.1, [0xA8, 0xA8, 0xB4], o);
                    }
                }
                SciFi => {
                    orect(img, x - s * 0.3, fy - s * 0.24, s * 0.6, s * 0.24, STEEL, o);
                    odisc(img, x, fy - s * 0.38, s * 0.18, [0xD8, 0xDE, 0xE8], o);
                    let tip = if up { (x + s * 0.18, fy - s * 0.95) } else { (x + s * 0.62, fy - s * 0.48) };
                    oline(img, (x, fy - s * 0.4), tip, s * 0.08, STEEL_D, o);
                    disc(img, tip.0, tip.1, s * 0.05, [0x6C, 0xE0, 0xFF], 1.0);
                }
                _ => {
                    // Cannon / field gun on wheels.
                    let tip = if up { (x + s * 0.22, fy - s * 0.95) } else { (x + s * 0.62, fy - s * 0.42) };
                    oline(img, (x - s * 0.2, fy - s * 0.3), tip, s * 0.17, if era == Gunpowder { [0x3A, 0x3A, 0x40] } else { [0x5E, 0x6C, 0x4E] }, o);
                    odisc(img, x - s * 0.2, fy - s * 0.3, s * 0.11, if era == Gunpowder { [0x3A, 0x3A, 0x40] } else { [0x5E, 0x6C, 0x4E] }, o);
                    oline(img, (x - s * 0.15, fy - s * 0.25), (x - s * 0.55, fy - s * 0.05), s * 0.06, WOOD, o);
                    wheel(img, x - s * 0.08, fy - s * 0.2, s * 0.2, o);
                    if era == Gunpowder && !up {
                        for k in 0..3 {
                            odisc(img, x + s * 0.3 + k as f32 * s * 0.12, fy - s * 0.04, s * 0.05, [0x3A, 0x3A, 0x40], o * 0.5);
                        }
                    }
                }
            }
        }
        UnitClass::Naval => ship(img, x, fy - s * 0.2, s * 1.05, era, team, ut.is_carrier),
        UnitClass::AirFighter | UnitClass::AirBomber => airplane(img, x, fy, s, era, team, class == UnitClass::AirBomber),
        UnitClass::Fortification => match era {
            SciFi => spaceship(img, x, fy, s, class, team),
            Industrial => {
                let pts: Vec<(f32, f32)> = (0..=12)
                    .map(|k| {
                        let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 12.0;
                        (x + a.cos() * s * 0.5, fy + a.sin() * s * 0.5)
                    })
                    .collect();
                opoly(img, &pts, [0xB8, 0xB4, 0xA8], o);
                orect(img, x - s * 0.2, fy - s * 0.26, s * 0.4, s * 0.08, OUT, o * 0.4);
                flag(img, x, fy - s * 0.5, s * 0.35, team, o);
            }
            _ => {
                tower(img, x - s * 0.22, fy - s * 0.62, s * 0.44, s * 0.62, [0xD8, 0xD2, 0xC4], None, o);
                flag(img, x, fy - s * 0.72, s * 0.3, team, o);
            }
        },
        UnitClass::Transport => {
            let body = if era == SciFi { STEEL } else if era == Industrial { [0x7E, 0x8C, 0x64] } else { WOOD_L };
            orect(img, x - s * 0.45, fy - s * 0.45, s * 0.6, s * 0.28, body, o);
            orect(img, x + s * 0.15, fy - s * 0.38, s * 0.28, s * 0.21, team, o);
            wheel(img, x - s * 0.3, fy - s * 0.1, s * 0.11, o);
            wheel(img, x + s * 0.28, fy - s * 0.1, s * 0.11, o);
        }
    }
}

// ------------------------------------------------------------------ style

pub(super) struct Storybook;

impl Style for Storybook {
    fn table(&self) -> C {
        [0x4A, 0x34, 0x26]
    }

    fn base_of(&self, t: TerrainType, theme: CampaignTheme) -> C {
        look(t, theme).base
    }

    fn paint_ground(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, env: &HexEnv) {
        let t = env.terrain;
        let lk = look(t, env.theme);
        let (fx, fy) = (cx as f32, cy as f32);
        let o = ow(r);
        let space = env.theme == CampaignTheme::Space;
        let dirs = |pred: &dyn Fn(TerrainType) -> bool| -> Vec<usize> {
            (0..6).filter(|&d| env.nbs[d].map(pred).unwrap_or(false)).collect()
        };
        edge_details(img, fx, fy, r, env);
        if matches!(t, TerrainType::River | TerrainType::Bridge) {
            let (bank, water) = if space { ([0x3A, 0x2E, 0x5A], [0xB5, 0x8A, 0xD6]) } else { (SAND, WATER) };
            ribbon(img, fx, fy, r, &dirs(&is_water_like), r * 0.3, bank, water, o);
            if !space {
                for (px, py) in scatter_seeded(env.hex, 5, 2, 0.15, r, 0.2) {
                    wave(img, fx + px, fy + py, r * 0.06, WATER_L);
                }
            }
        }
        if t == TerrainType::Water && !space {
            // Sandy shore and a line of foam on every edge facing land.
            for d in dirs(&|n| !is_water_like(n)) {
                let e = DIR_EDGE[d];
                let (a, b) = (vertex(fx, fy, r * 0.94, e), vertex(fx, fy, r * 0.94, (e + 1) % 6));
                stroke(img, a, b, r * 0.12, SAND, 1.0);
                let (a2, b2) = (vertex(fx, fy, r * 0.82, e), vertex(fx, fy, r * 0.82, (e + 1) % 6));
                stroke(img, a2, b2, (r * 0.03).max(1.0), WHITE, 0.85);
            }
        }
        if is_road_like(t) && t != TerrainType::Bridge {
            let hub = matches!(t, TerrainType::Town | TerrainType::City | TerrainType::Fort | TerrainType::Airfield);
            let roads = dirs(&|n| matches!(n, TerrainType::Road | TerrainType::Bridge) || (!hub && is_road_like(n)));
            if !roads.is_empty() {
                let (edge, fill) = if space { ([0x3A, 0x4A, 0x7A], [0x8A, 0xA8, 0xE0]) } else { ([0xC9, 0xA7, 0x66], [0xEE, 0xD4, 0x96]) };
                ribbon(img, fx, fy, r, &roads, r * 0.14, edge, fill, o * 0.5);
                if !space {
                    for (px, py) in scatter_seeded(env.hex, 6, 3, 0.25, r, 0.12) {
                        disc(img, fx + px, fy + py, (r * 0.015).max(1.0), [0xB8, 0x98, 0x60], 1.0);
                    }
                }
            }
        }
        if t == TerrainType::Bridge {
            // Wooden bridge across the river, oriented along the road links (or across).
            let roads = dirs(&|n| is_road_like(n) && !is_water_like(n));
            let (a, b) = match roads.as_slice() {
                [d1, d2, ..] => (edge_mid(fx, fy, r * 0.8, *d1), edge_mid(fx, fy, r * 0.8, *d2)),
                [d1] => (edge_mid(fx, fy, r * 0.8, *d1), (fx * 2.0 - edge_mid(fx, fy, r * 0.8, *d1).0, fy * 2.0 - edge_mid(fx, fy, r * 0.8, *d1).1)),
                _ => ((fx - r * 0.5, fy), (fx + r * 0.5, fy)),
            };
            oline(img, a, b, r * 0.26, WOOD_L, o);
            let n = 6;
            for k in 1..n {
                let t = k as f32 / n as f32;
                let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                let (nx, ny) = (-(b.1 - a.1), b.0 - a.0);
                let len = (nx * nx + ny * ny).sqrt().max(1.0);
                let (ux, uy) = (nx / len * r * 0.12, ny / len * r * 0.12);
                stroke(img, (p.0 - ux, p.1 - uy), (p.0 + ux, p.1 + uy), 1.0, WOOD, 1.0);
            }
        }
        paint_symbols(img, cx, cy, r, env, &lk);
    }

    fn paint_unknown(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32) {
        // Unknown lands hide behind fluffy clouds.
        for_hex_pixels(cx, cy, r + 0.6, |x, y, _, dy| {
            let t = (dy / r + 1.0) / 2.0;
            put(img, x, y, mix([0xC9, 0xE6, 0xF5], [0xA8, 0xD2, 0xEC], t));
        });
        let (fx, fy) = (cx as f32, cy as f32);
        let k = hash(cx, cy, 5) % 3;
        cloud(img, fx - r * 0.2, fy - r * 0.1 + k as f32 * 2.0, r * 0.32, [0xF4, 0xFA, 0xFF]);
        cloud(img, fx + r * 0.28, fy + r * 0.28, r * 0.22, [0xE6, 0xF2, 0xFA]);
    }

    fn fog(&self) -> (C, f32) {
        ([0xE8, 0xF2, 0xF8], 0.38)
    }

    fn grid(&self) -> (C, f32) {
        (OUT, 0.16)
    }

    fn pencils(&self) -> Pencils {
        Pencils { blue: [0x3F, 0x8F, 0xE8], red: [0xE5, 0x53, 0x4B], brass: GOLD, paper: WHITE }
    }

    fn draw_counter(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, unit: &Unit, game: &GameState, other_layer: bool) {
        let ut = game.unit_type(&unit.type_id);
        let eff = game.unit_effective_type(unit);
        let own = unit.side == Side::Player;
        let can_act = own && game.unit_can_act(unit);
        let team = if own { TEAM_BLUE } else { TEAM_RED };
        let rr = r * 0.62;
        let (x, y) = (cx as f32, cy as f32 + r * 0.1);
        let o = ow(r) * 1.2;
        let space = game.active_theme() == CampaignTheme::Space;
        let era = game.campaign.meta.art_era_for(&game.scenario);

        // Token: shadow, team rim, picture window.
        ellipse(img, x + rr * 0.08, y + rr * 0.95, rr * 0.9, rr * 0.22, OUT, 0.35);
        odisc(img, x, y, rr, team, o);
        disc(img, x - rr * 0.1, y - rr * 0.12, rr * 0.88, mix(team, WHITE, 0.25), 0.6);
        let inner = rr * 0.8;
        for yy in (y - inner) as i32..=(y + inner) as i32 {
            let t = ((yy as f32 - (y - inner)) / (2.0 * inner)).clamp(0.0, 1.0);
            let c = if space { mix(NIGHT, [0x3A, 0x2E, 0x6A], t) } else { mix([0xE6, 0xF4, 0xFF], [0xD4, 0xEC, 0xF8], t) };
            for xx in (x - inner) as i32..=(x + inner) as i32 {
                let d = ((xx as f32 + 0.5 - x).powi(2) + (yy as f32 + 0.5 - y).powi(2)).sqrt();
                if d <= inner {
                    blend(img, xx, yy, c, 1.0);
                }
            }
        }
        if space {
            twinkle(img, x - inner * 0.5, y - inner * 0.45, inner * 0.08, GOLD_L);
            disc(img, x + inner * 0.45, y - inner * 0.55, 1.0, WHITE, 1.0);
        } else {
            // Grass hill the character stands on.
            for yy in (y + inner * 0.35) as i32..=(y + inner) as i32 {
                for xx in (x - inner) as i32..=(x + inner) as i32 {
                    let d = ((xx as f32 + 0.5 - x).powi(2) + (yy as f32 + 0.5 - y).powi(2)).sqrt();
                    let hill = (yy as f32) > y + inner * 0.42 + ((xx as f32 - x) / inner).powi(2) * inner * 0.12;
                    if d <= inner && hill {
                        blend(img, xx, yy, [0x8D, 0xC2, 0x6F], 1.0);
                    }
                }
            }
        }
        let s = inner * 1.38;
        character(img, x, y + inner * 0.64, s, eff, era, space, team);
        if unit.embarked && !space {
            wheel(img, x - inner * 0.45, y + inner * 0.62, inner * 0.12, o * 0.6);
            wheel(img, x + inner * 0.45, y + inner * 0.62, inner * 0.12, o * 0.6);
        }
        // Spent units sleep: the whole token drains to grey.
        if own && !can_act {
            for yy in (y - rr - o) as i32..=(y + rr + o) as i32 {
                for xx in (x - rr - o) as i32..=(x + rr + o) as i32 {
                    let d = ((xx as f32 + 0.5 - x).powi(2) + (yy as f32 + 0.5 - y).powi(2)).sqrt();
                    if d <= rr + o && xx >= 0 && yy >= 0 && (xx as u32) < img.width() && (yy as u32) < img.height() {
                        let p = img.get_pixel_mut(xx as u32, yy as u32);
                        let g = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8;
                        for c in 0..3 {
                            p[c] = (p[c] as f32 * 0.35 + g as f32 * 0.65) as u8;
                        }
                    }
                }
            }
            for (k, sz) in [(0.0f32, 1.0f32), (1.0, 0.75)] {
                draw_text(img, (x + rr * 0.35 + k * rr * 0.22) as i32, (y - rr * 0.85 - k * rr * 0.25) as i32, "Z", if sz > 0.9 { 2 } else { 1 }, WHITE);
            }
        }

        // Strength bubble (bottom left).
        let sc = if r >= 40.0 { 2 } else { 1 };
        let bx = x - rr * 0.72;
        let by = y + rr * 0.62;
        let br = rr * 0.3;
        odisc(img, bx, by, br, WHITE, o * 0.8);
        let s_txt = unit.strength.to_string();
        let tw = s_txt.chars().count() as i32 * 4 * sc - sc;
        let col = if own && unit.is_core { [0xC2, 0x7A, 0x12] } else { OUT };
        draw_text(img, bx as i32 - tw / 2, by as i32 - 5 * sc / 2, &s_txt, sc, col);

        // Veteran stars along the top of the rim.
        let stars = unit.stars();
        for k in 0..stars {
            let a = -std::f32::consts::FRAC_PI_2 + (k as f32 - (stars - 1) as f32 / 2.0) * 0.42;
            star5(img, x + a.cos() * rr, y + a.sin() * rr, rr * 0.16, GOLD, o * 0.6);
        }

        // Can-act bubbles (right): green = may move, orange-red = may attack.
        if own {
            let (can_move, can_attack) = game.unit_action_flags(unit);
            for (i, (on, c)) in [(can_move, if ut.has_recon_move() { GOLD } else { GO }), (can_attack, TEAM_RED)].into_iter().enumerate() {
                if on {
                    odisc(img, x + rr * 0.92, y + rr * (-0.12 + i as f32 * 0.42), rr * 0.13, c, o * 0.6);
                }
            }
        }
        // Aura sparkle (top left) and other-layer arrow (top right).
        if ut.aura_bonus > 0 || game.aura_bonus_for(unit.id) > 0 {
            let s = if ut.aura_bonus > 0 { rr * 0.18 } else { rr * 0.11 };
            twinkle(img, x - rr * 0.82, y - rr * 0.72, s, GOLD);
        }
        if other_layer {
            let (ax, ay) = (x + rr * 0.8, y - rr * 0.78);
            opoly(img, &[(ax, ay - rr * 0.16), (ax + rr * 0.14, ay + rr * 0.08), (ax - rr * 0.14, ay + rr * 0.08)], GOLD, o * 0.6);
        }
    }

    fn draw_objective(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, owner: Option<Side>, victory: bool, deploy: bool) {
        let o = ow(r);
        let c = match owner {
            Some(Side::Player) => TEAM_BLUE,
            Some(Side::Enemy) => TEAM_RED,
            None => WHITE,
        };
        let (px, base) = (cx as f32 - r * 0.5, cy as f32 - r * 0.4);
        oline(img, (px, base), (px, base - r * 0.45), (r * 0.035).max(1.0), WOOD, o * 0.7);
        opoly(img, &[(px, base - r * 0.45), (px + r * 0.32, base - r * 0.36), (px, base - r * 0.26)], c, o * 0.8);
        if victory {
            star5(img, px + r * 0.42, base - r * 0.3, r * 0.12, GOLD, o * 0.8);
        }
        if deploy {
            // A little camp tent.
            let (tx, ty) = (cx as f32 + r * 0.42, cy as f32 - r * 0.42);
            opoly(img, &[(tx - r * 0.13, ty + r * 0.1), (tx, ty - r * 0.1), (tx + r * 0.13, ty + r * 0.1)], [0xF0, 0xA0, 0x4B], o * 0.7);
            polygon(img, &[(tx - r * 0.03, ty + r * 0.1), (tx, ty), (tx + r * 0.03, ty + r * 0.1)], OUT, 1.0);
        }
    }
}

// ------------------------------------------------------------------ iconic figures
//
// Units may carry a `figure` in their campaign data (kind + colours) to look like a recognisable
// character or machine. Kinds describe a look, not a setting; the campaign decides who wears it.

fn hex_col(v: &Option<String>, default: C) -> C {
    v.as_deref()
        .and_then(|s| {
            let s = s.trim_start_matches('#');
            if s.len() != 6 {
                return None;
            }
            let n = u32::from_str_radix(s, 16).ok()?;
            Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
        })
        .unwrap_or(default)
}

/// Rounded dome above `cy` (helmets, hoods, hats).
fn dome(cx: f32, cy: f32, rx: f32, ry: f32) -> Vec<(f32, f32)> {
    (0..=12)
        .map(|k| {
            let a = std::f32::consts::PI + k as f32 * std::f32::consts::PI / 12.0;
            (cx + a.cos() * rx, cy + a.sin() * ry)
        })
        .collect()
}

/// Glowing energy blade from `a` to `b`: coloured halo with a white core.
fn energy_blade(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), s: f32, c: C) {
    stroke(img, a, b, (s * 0.09).max(2.0), c, 0.45);
    stroke(img, a, b, (s * 0.05).max(1.5), c, 1.0);
    stroke(img, a, b, (s * 0.02).max(1.0), WHITE, 1.0);
    stroke(img, (a.0 - (b.0 - a.0) * 0.18, a.1 - (b.1 - a.1) * 0.18), a, (s * 0.05).max(1.5), STEEL, 1.0);
}

/// Plain chibi body: legs, torso and hands (no head).
fn chibi_body(img: &mut RgbaImage, x: f32, fy: f32, s: f32, torso: C, legs: C, hands: C, o: f32) {
    orect(img, x - s * 0.15, fy - s * 0.2, s * 0.12, s * 0.2, legs, o);
    orect(img, x + s * 0.03, fy - s * 0.2, s * 0.12, s * 0.2, legs, o);
    orect(img, x - s * 0.19, fy - s * 0.47, s * 0.38, s * 0.3, torso, o);
    odisc(img, x - s * 0.24, fy - s * 0.32, s * 0.06, hands, o * 0.7);
    odisc(img, x + s * 0.27, fy - s * 0.32, s * 0.06, hands, o * 0.7);
}

fn eyes(img: &mut RgbaImage, hx: f32, hy: f32, hr: f32, c: C) {
    disc(img, hx - hr * 0.35, hy + hr * 0.05, (hr * 0.13).max(1.0), c, 1.0);
    disc(img, hx + hr * 0.35, hy + hr * 0.05, (hr * 0.13).max(1.0), c, 1.0);
}

/// Draws the iconic figure described by `fig`; returns false for an unknown kind (fallback art).
#[allow(clippy::too_many_arguments)]
fn iconic(img: &mut RgbaImage, x: f32, fy: f32, s: f32, fig: &crate::data::FigureDef, team: C, space: bool) -> bool {
    let o = (s / 26.0).max(1.0);
    let main = |d: C| hex_col(&fig.main, d);
    let trim = |d: C| hex_col(&fig.trim, d);
    let accent = |d: C| hex_col(&fig.accent, d);
    let hair = |d: C| hex_col(&fig.hair, d);
    let (hx, hy, hr) = (x, fy - s * 0.66, s * 0.24);
    match fig.kind.as_str() {
        // Grey wizard: long robe, tall pointed hat with a wide brim, long white beard, staff.
        "wizard" => {
            let robe = main([0x9A, 0x9A, 0xA0]);
            oline(img, (x + s * 0.3, fy), (x + s * 0.36, fy - s * 1.0), (s * 0.06).max(1.5), WOOD, o);
            odisc(img, x + s * 0.36, fy - s * 1.02, s * 0.06, accent(WOOD_L), o * 0.7);
            opoly(img, &[(x - s * 0.18, fy - s * 0.5), (x + s * 0.18, fy - s * 0.5), (x + s * 0.3, fy), (x - s * 0.3, fy)], robe, o);
            odisc(img, x + s * 0.3, fy - s * 0.36, s * 0.06, SKIN, o * 0.7);
            odisc(img, hx, hy, hr, SKIN, o);
            eyes(img, hx, hy, hr, OUT);
            let beard = hair([0xF4, 0xF4, 0xF2]);
            opoly(img, &[(hx - hr * 0.85, hy + hr * 0.15), (hx + hr * 0.85, hy + hr * 0.15), (hx + hr * 0.3, fy - s * 0.2), (hx, fy - s * 0.12), (hx - hr * 0.3, fy - s * 0.2)], beard, o * 0.8);
            stroke(img, (hx - hr * 0.5, hy + hr * 0.3), (hx + hr * 0.5, hy + hr * 0.3), (hr * 0.2).max(1.0), beard, 1.0);
            let hat = trim(shade(robe, 0.85));
            oell(img, hx, hy - hr * 0.7, hr * 1.7, hr * 0.32, hat, o);
            opoly(img, &[(hx - hr * 0.8, hy - hr * 0.75), (hx + hr * 0.8, hy - hr * 0.75), (hx + hr * 0.55, hy - hr * 2.2), (hx + hr * 0.15, hy - hr * 2.0)], hat, o);
        }
        // Hooded wraith: ragged black robe, a void under the hood, a pale sword.
        "wraith" => {
            let cloak = main([0x1A, 0x1A, 0x22]);
            let hem: Vec<(f32, f32)> = vec![
                (x - s * 0.2, fy - s * 0.55),
                (x + s * 0.2, fy - s * 0.55),
                (x + s * 0.34, fy),
                (x + s * 0.22, fy - s * 0.07),
                (x + s * 0.1, fy),
                (x - s * 0.02, fy - s * 0.08),
                (x - s * 0.14, fy),
                (x - s * 0.24, fy - s * 0.06),
                (x - s * 0.34, fy),
            ];
            opoly(img, &hem, cloak, o);
            oline(img, (x + s * 0.28, fy - s * 0.3), (x + s * 0.5, fy - s * 0.85), (s * 0.06).max(1.5), STEEL, o);
            stroke(img, (x + s * 0.22, fy - s * 0.32), (x + s * 0.36, fy - s * 0.27), (s * 0.04).max(1.0), cloak, 1.0);
            let hood = dome(hx, hy + hr * 0.4, hr * 1.25, hr * 1.7);
            opoly(img, &hood, cloak, o);
            oell(img, hx, hy + hr * 0.15, hr * 0.7, hr * 0.8, [0x05, 0x05, 0x0A], o * 0.4);
            let glow = accent([0xC8, 0xD8, 0xE8]);
            disc(img, hx - hr * 0.25, hy + hr * 0.05, (hr * 0.1).max(1.0), glow, 0.9);
            disc(img, hx + hr * 0.25, hy + hr * 0.05, (hr * 0.1).max(1.0), glow, 0.9);
        }
        // Robed knight: brown cloak over a pale tunic, short beard, glowing blade.
        "robed_knight" => {
            let cloak = main([0x7A, 0x52, 0x36]);
            let tunic = trim([0xE2, 0xD2, 0xB0]);
            opoly(img, &[(x - s * 0.22, fy - s * 0.5), (x + s * 0.22, fy - s * 0.5), (x + s * 0.32, fy - s * 0.04), (x - s * 0.32, fy - s * 0.04)], cloak, o);
            chibi_body(img, x, fy, s, tunic, shade(tunic, 0.8), SKIN, o);
            rect(img, (x - s * 0.19) as i32, (fy - s * 0.3) as i32, (s * 0.38) as i32, (s * 0.05).max(1.0) as i32, WOOD, 1.0);
            energy_blade(img, (x + s * 0.27, fy - s * 0.34), (x + s * 0.55, fy - s * 0.98), s, accent([0x6F, 0xC8, 0xFF]));
            odisc(img, x + s * 0.27, fy - s * 0.32, s * 0.06, SKIN, o * 0.7);
            odisc(img, hx, hy, hr, SKIN, o);
            let h = hair([0xC8, 0x74, 0x3A]);
            opoly(img, &dome(hx, hy - hr * 0.2, hr * 1.02, hr * 0.85), h, o * 0.8);
            eyes(img, hx, hy, hr, OUT);
            let beard: Vec<(f32, f32)> = (0..=8)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::PI / 8.0;
                    (hx + a.cos() * hr * 0.85, hy + hr * 0.25 + a.sin() * hr * 0.75)
                })
                .collect();
            polygon(img, &beard, h, 1.0);
            stroke(img, (hx - hr * 0.2, hy + hr * 0.45), (hx + hr * 0.2, hy + hr * 0.45), 1.0, OUT, 0.8);
        }
        // Dark knight: black cape, flared helmet with a triangular grille, chest panel, red blade.
        "dark_knight" => {
            let black = main([0x18, 0x18, 0x1E]);
            opoly(img, &[(x - s * 0.24, fy - s * 0.52), (x + s * 0.24, fy - s * 0.52), (x + s * 0.4, fy), (x - s * 0.4, fy)], shade(black, 1.3), o);
            chibi_body(img, x, fy, s, black, black, black, o);
            orect(img, x - s * 0.09, fy - s * 0.43, s * 0.18, s * 0.1, [0x5A, 0x5A, 0x66], o * 0.6);
            for (i, c) in [[0xE5, 0x45, 0x3B], [0x4C, 0xC0, 0x5A], [0x3F, 0x8F, 0xE8]].iter().enumerate() {
                rect(img, (x - s * 0.06 + i as f32 * s * 0.05) as i32, (fy - s * 0.4) as i32, (s * 0.03).max(1.0) as i32, (s * 0.03).max(1.0) as i32, *c, 1.0);
            }
            energy_blade(img, (x + s * 0.27, fy - s * 0.34), (x + s * 0.55, fy - s * 0.98), s, accent([0xFF, 0x3A, 0x30]));
            // Flared helmet.
            opoly(img, &[(hx - hr * 1.0, hy - hr * 0.2), (hx + hr * 1.0, hy - hr * 0.2), (hx + hr * 1.25, hy + hr * 1.05), (hx - hr * 1.25, hy + hr * 1.05)], black, o);
            opoly(img, &dome(hx, hy - hr * 0.15, hr * 1.0, hr * 0.95), black, o);
            oell(img, hx - hr * 0.38, hy + hr * 0.05, hr * 0.28, hr * 0.2, [0x2E, 0x2E, 0x3A], o * 0.4);
            oell(img, hx + hr * 0.38, hy + hr * 0.05, hr * 0.28, hr * 0.2, [0x2E, 0x2E, 0x3A], o * 0.4);
            opoly(img, &[(hx - hr * 0.3, hy + hr * 0.35), (hx + hr * 0.3, hy + hr * 0.35), (hx, hy + hr * 0.9)], [0x5A, 0x5A, 0x66], o * 0.5);
            disc(img, hx - hr * 0.45, hy - hr * 0.35, hr * 0.15, [0x5A, 0x5A, 0x66], 0.8);
        }
        // T-visor trooper: white armour with coloured markings and a black T visor.
        "trooper_t" => {
            let armor = main([0xF2, 0xF2, 0xEE]);
            let mark = trim([0x3F, 0x7F, 0xD6]);
            chibi_body(img, x, fy, s, armor, armor, [0x2A, 0x2A, 0x30], o);
            rect(img, (x - s * 0.19) as i32, (fy - s * 0.47) as i32, (s * 0.38) as i32, (s * 0.06).max(1.0) as i32, mark, 1.0);
            rect(img, (x - s * 0.15) as i32, (fy - s * 0.12) as i32, (s * 0.3) as i32, (s * 0.04).max(1.0) as i32, mark, 1.0);
            orect(img, x + s * 0.2, fy - s * 0.42, s * 0.24, s * 0.08, [0x2A, 0x2A, 0x30], o * 0.7);
            opoly(img, &dome(hx, hy + hr * 0.6, hr * 1.12, hr * 1.6), armor, o);
            rect(img, (hx - hr * 1.0) as i32, (hy - hr * 0.6) as i32, (hr * 2.0) as i32, (hr * 0.22).max(1.0) as i32, mark, 1.0);
            let v = (hr * 0.22).max(1.5);
            rect(img, (hx - hr * 0.72) as i32, (hy - hr * 0.05) as i32, (hr * 1.44) as i32, v as i32, [0x16, 0x16, 0x1C], 1.0);
            rect(img, (hx - v / 2.0) as i32, (hy - hr * 0.05) as i32, v as i32, (hr * 0.75) as i32, [0x16, 0x16, 0x1C], 1.0);
        }
        // Lens trooper: rounded helmet with two dark eye lenses and a frowning grille.
        "trooper_lens" => {
            let armor = main([0xF4, 0xF4, 0xF2]);
            let gaps = trim([0x22, 0x22, 0x28]);
            chibi_body(img, x, fy, s, armor, armor, gaps, o);
            rect(img, (x - s * 0.19) as i32, (fy - s * 0.3) as i32, (s * 0.38) as i32, (s * 0.04).max(1.0) as i32, gaps, 1.0);
            orect(img, x + s * 0.2, fy - s * 0.42, s * 0.24, s * 0.08, [0x22, 0x22, 0x28], o * 0.7);
            opoly(img, &dome(hx, hy + hr * 0.6, hr * 1.12, hr * 1.6), armor, o);
            let lens = accent([0x16, 0x16, 0x1C]);
            // Teardrop eye lenses: wide at the brow, tapering down and outward.
            for k in [-1.0f32, 1.0] {
                let lens_pts = [
                    (hx + k * hr * 0.12, hy - hr * 0.42),
                    (hx + k * hr * 0.62, hy - hr * 0.38),
                    (hx + k * hr * 0.7, hy - hr * 0.1),
                    (hx + k * hr * 0.5, hy + hr * 0.12),
                    (hx + k * hr * 0.22, hy - hr * 0.12),
                ];
                opoly(img, &lens_pts, lens, o * 0.3);
                disc(img, hx + k * hr * 0.42, hy - hr * 0.26, (hr * 0.07).max(1.0), WHITE, 0.5);
            }
            for k in 0..8 {
                let a = std::f32::consts::PI * 1.15 + k as f32 * std::f32::consts::PI * 0.7 / 7.0;
                let p = (hx + a.cos() * hr * 0.4, hy + hr * 0.95 + a.sin() * hr * 0.35);
                disc(img, p.0, p.1, (hr * 0.08).max(1.0), [0x5A, 0x5A, 0x66], 1.0);
            }
            stroke(img, (hx - hr * 0.95, hy + hr * 0.6), (hx - hr * 0.55, hy + hr * 0.75), 1.0, gaps, 0.8);
            stroke(img, (hx + hr * 0.95, hy + hr * 0.6), (hx + hr * 0.55, hy + hr * 0.75), 1.0, gaps, 0.8);
        }
        // Thin droid: spindly tan limbs, long snout head, blaster.
        "droid_thin" => {
            let c = main([0xD6, 0xC4, 0x9A]);
            let w = (s * 0.05).max(1.5);
            oline(img, (x - s * 0.08, fy), (x - s * 0.05, fy - s * 0.3), w, c, o);
            oline(img, (x + s * 0.08, fy), (x + s * 0.05, fy - s * 0.3), w, c, o);
            orect(img, x - s * 0.12, fy - s * 0.5, s * 0.24, s * 0.22, c, o);
            orect(img, x - s * 0.2, fy - s * 0.48, s * 0.1, s * 0.16, shade(c, 0.85), o * 0.7);
            oline(img, (x + s * 0.1, fy - s * 0.45), (x + s * 0.3, fy - s * 0.35), w, c, o);
            orect(img, x + s * 0.24, fy - s * 0.42, s * 0.22, s * 0.07, [0x3A, 0x3A, 0x40], o * 0.6);
            oline(img, (x, fy - s * 0.5), (x, fy - s * 0.62), w, c, o);
            oell(img, x + s * 0.08, fy - s * 0.7, s * 0.24, s * 0.09, c, o);
            oell(img, x - s * 0.08, fy - s * 0.74, s * 0.08, s * 0.08, c, o * 0.8);
            disc(img, x - s * 0.06, fy - s * 0.74, (s * 0.025).max(1.0), OUT, 1.0);
        }
        // Heavy droid: huge chest, tiny head, arm cannons.
        "droid_heavy" => {
            let c = main([0x7E, 0x8F, 0xA6]);
            orect(img, x - s * 0.16, fy - s * 0.22, s * 0.12, s * 0.22, shade(c, 0.85), o);
            orect(img, x + s * 0.04, fy - s * 0.22, s * 0.12, s * 0.22, shade(c, 0.85), o);
            opoly(img, &[(x - s * 0.3, fy - s * 0.7), (x + s * 0.3, fy - s * 0.7), (x + s * 0.2, fy - s * 0.22), (x - s * 0.2, fy - s * 0.22)], c, o);
            orect(img, x - s * 0.42, fy - s * 0.66, s * 0.14, s * 0.32, shade(c, 0.8), o);
            orect(img, x + s * 0.28, fy - s * 0.66, s * 0.14, s * 0.32, shade(c, 0.8), o);
            oell(img, x, fy - s * 0.76, s * 0.09, s * 0.07, shade(c, 0.9), o);
            rect(img, (x - s * 0.05) as i32, (fy - s * 0.77) as i32, (s * 0.1) as i32, (s * 0.02).max(1.0) as i32, [0xE5, 0x45, 0x3B], 1.0);
        }
        // Cyborg general: bone-white mask with yellow eyes, cape, several blades.
        "cyborg" => {
            let bone = main([0xEE, 0xE8, 0xDA]);
            let cape = trim([0x4A, 0x55, 0x66]);
            opoly(img, &[(x - s * 0.22, fy - s * 0.55), (x + s * 0.22, fy - s * 0.55), (x + s * 0.36, fy), (x - s * 0.36, fy)], cape, o);
            let w = (s * 0.05).max(1.5);
            oline(img, (x - s * 0.08, fy), (x - s * 0.06, fy - s * 0.3), w, bone, o);
            oline(img, (x + s * 0.08, fy), (x + s * 0.06, fy - s * 0.3), w, bone, o);
            orect(img, x - s * 0.14, fy - s * 0.52, s * 0.28, s * 0.24, bone, o);
            for (i, (dx, a)) in [(-0.42f32, -0.9f32), (-0.3, -0.55), (0.3, 0.55), (0.42, 0.9)].iter().enumerate() {
                let hand = (x + dx * s * 0.6, fy - s * 0.4);
                let tip = (hand.0 + a.sin() * s * 0.5, hand.1 - a.cos().abs() * s * 0.5);
                energy_blade(img, hand, tip, s * 0.8, if i % 2 == 0 { accent([0x4C, 0xC0, 0x5A]) } else { [0x6F, 0xC8, 0xFF] });
            }
            opoly(img, &[(hx - hr * 0.9, hy - hr * 0.5), (hx + hr * 0.9, hy - hr * 0.5), (hx + hr * 0.5, hy + hr * 0.9), (hx - hr * 0.5, hy + hr * 0.9)], bone, o);
            oell(img, hx - hr * 0.38, hy, hr * 0.2, hr * 0.14, [0xF2, 0xC2, 0x32], o * 0.5);
            oell(img, hx + hr * 0.38, hy, hr * 0.2, hr * 0.14, [0xF2, 0xC2, 0x32], o * 0.5);
            disc(img, hx - hr * 0.38, hy, (hr * 0.06).max(1.0), OUT, 1.0);
            disc(img, hx + hr * 0.38, hy, (hr * 0.06).max(1.0), OUT, 1.0);
        }
        // Elf archer: long fair hair, pointed ears, grey-green cloak, longbow.
        "elf_archer" => {
            let cloak = main([0x5E, 0x7E, 0x5A]);
            let h = hair([0xF2, 0xDC, 0x8A]);
            opoly(img, &[(hx - hr * 0.95, hy - hr * 0.2), (hx + hr * 0.95, hy - hr * 0.2), (hx + hr * 0.8, fy - s * 0.35), (hx - hr * 0.8, fy - s * 0.35)], h, o);
            opoly(img, &[(x - s * 0.22, fy - s * 0.5), (x + s * 0.22, fy - s * 0.5), (x + s * 0.3, fy - s * 0.06), (x - s * 0.3, fy - s * 0.06)], cloak, o);
            chibi_body(img, x, fy, s, trim([0x9A, 0xB8, 0x8A]), shade(cloak, 0.8), SKIN, o);
            for k in 0..8 {
                let a0 = -1.2 + k as f32 * 0.3;
                let p = |a: f32| (x + s * 0.18 + a.cos() * s * 0.16, fy - s * 0.4 + a.sin() * s * 0.38);
                stroke(img, p(a0), p(a0 + 0.3), (s * 0.04).max(1.0), WOOD_L, 1.0);
            }
            opoly(img, &[(hx - hr * 0.9, hy), (hx - hr * 1.45, hy - hr * 0.45), (hx - hr * 0.85, hy + hr * 0.25)], SKIN, o * 0.6);
            opoly(img, &[(hx + hr * 0.9, hy), (hx + hr * 1.45, hy - hr * 0.45), (hx + hr * 0.85, hy + hr * 0.25)], SKIN, o * 0.6);
            odisc(img, hx, hy, hr, SKIN, o);
            opoly(img, &dome(hx, hy - hr * 0.15, hr * 1.02, hr * 0.9), h, o * 0.8);
            eyes(img, hx, hy, hr, OUT);
        }
        // Dwarf: horned helmet, big beard, axe.
        "dwarf" => {
            figure(img, x, fy, s * 0.86, main([0x8A, 0x6A, 0x4A]), Hat::Horned, Gear::Axe, true, false);
        }
        // Orc: green-grey skin, fangs, rough helmet, curved blade; hunched.
        "orc" | "brute" => {
            let brute = fig.kind == "brute";
            let skin = main(if brute { [0x6A, 0x5E, 0x54] } else { [0x86, 0x9A, 0x62] });
            let armor = trim(if brute { [0x26, 0x24, 0x28] } else { [0x5A, 0x4A, 0x3A] });
            let sc = if brute { s * 1.05 } else { s * 0.92 };
            let (hx, hy, hr) = (x, fy - sc * 0.62, sc * 0.24);
            chibi_body(img, x, fy, sc, armor, shade(armor, 0.8), skin, o);
            if brute {
                oell(img, x - sc * 0.28, fy - sc * 0.32, sc * 0.15, sc * 0.2, [0x26, 0x24, 0x28], o);
                odisc(img, x - sc * 0.28, fy - sc * 0.32, sc * 0.06, WHITE, 0.0);
                oline(img, (x + sc * 0.27, fy), (x + sc * 0.3, fy - sc * 1.05), (sc * 0.05).max(1.5), WOOD, o);
                opoly(img, &[(x + sc * 0.3, fy - sc * 1.15), (x + sc * 0.37, fy - sc * 1.0), (x + sc * 0.23, fy - sc * 1.0)], STEEL, o * 0.7);
            } else {
                for k in 0..6 {
                    let a0 = -0.4 - k as f32 * 0.2;
                    let p = |a: f32| (x + sc * 0.27 + a.cos() * sc * 0.4 - sc * 0.4, fy - sc * 0.32 + a.sin() * sc * 0.4);
                    stroke(img, p(a0), p(a0 - 0.2), (sc * 0.06).max(1.5), STEEL, 1.0);
                }
            }
            odisc(img, hx, hy, hr, skin, o);
            eyes(img, hx, hy, hr, [0xF2, 0xC2, 0x32]);
            opoly(img, &[(hx - hr * 0.35, hy + hr * 0.45), (hx - hr * 0.25, hy + hr * 0.75), (hx - hr * 0.15, hy + hr * 0.45)], WHITE, o * 0.3);
            opoly(img, &[(hx + hr * 0.35, hy + hr * 0.45), (hx + hr * 0.25, hy + hr * 0.75), (hx + hr * 0.15, hy + hr * 0.45)], WHITE, o * 0.3);
            if brute {
                // White hand painted across the face.
                odisc(img, hx + hr * 0.1, hy - hr * 0.1, hr * 0.28, WHITE, 0.0);
                for k in 0..4 {
                    stroke(img, (hx - hr * 0.1 + k as f32 * hr * 0.15, hy - hr * 0.2), (hx - hr * 0.25 + k as f32 * hr * 0.22, hy - hr * 0.8), (hr * 0.1).max(1.0), WHITE, 1.0);
                }
            } else {
                opoly(img, &dome(hx, hy - hr * 0.3, hr * 1.0, hr * 0.75), [0x6A, 0x5E, 0x50], o);
            }
        }
        // Guard with a winged helmet and a white tree on a black surcoat.
        "winged_guard" => {
            let coat = main([0x1E, 0x1E, 0x26]);
            let silver = trim([0xD8, 0xDC, 0xE2]);
            chibi_body(img, x, fy, s, coat, [0x3A, 0x3A, 0x44], SKIN, o);
            stroke(img, (x, fy - s * 0.44), (x, fy - s * 0.22), 1.0, WHITE, 1.0);
            for k in [-1.0f32, 1.0] {
                stroke(img, (x, fy - s * 0.38), (x + k * s * 0.08, fy - s * 0.44), 1.0, WHITE, 1.0);
            }
            oline(img, (x + s * 0.27, fy), (x + s * 0.27, fy - s * 1.0), (s * 0.04).max(1.5), WOOD, o);
            opoly(img, &[(x + s * 0.27, fy - s * 1.1), (x + s * 0.32, fy - s * 0.98), (x + s * 0.22, fy - s * 0.98)], silver, o * 0.6);
            odisc(img, hx, hy, hr, SKIN, o);
            eyes(img, hx, hy, hr, OUT);
            opoly(img, &dome(hx, hy - hr * 0.15, hr * 1.05, hr * 1.5), silver, o);
            for k in [-1.0f32, 1.0] {
                opoly(img, &[(hx + k * hr * 0.95, hy - hr * 0.5), (hx + k * hr * 1.7, hy - hr * 1.35), (hx + k * hr * 1.0, hy - hr * 1.0)], WHITE, o * 0.6);
            }
        }
        // Hooded ranger with a bow.
        "ranger" => figure(img, x, fy, s, main([0x4E, 0x6A, 0x3A]), Hat::Hood, Gear::Bow, false, true),
        // Rebel soldier: helmet and vest over a tan shirt, blaster.
        "rebel" => {
            let vest = main([0x6E, 0x5E, 0x46]);
            chibi_body(img, x, fy, s, trim([0xD8, 0xC8, 0xA0]), [0x5A, 0x5A, 0x50], SKIN, o);
            orect(img, x - s * 0.17, fy - s * 0.46, s * 0.34, s * 0.16, vest, o * 0.6);
            orect(img, x + s * 0.2, fy - s * 0.42, s * 0.22, s * 0.08, [0x3A, 0x3A, 0x40], o * 0.6);
            odisc(img, hx, hy, hr, SKIN, o);
            eyes(img, hx, hy, hr, OUT);
            opoly(img, &dome(hx, hy - hr * 0.15, hr * 1.1, hr * 0.95), [0xE8, 0xE0, 0xC8], o);
        }
        // Horse rider in a green cloak with a crested helmet.
        "horse_rider" => {
            horse(img, x - s * 0.05, fy, s, hair([0x9A, 0x66, 0x3E]), o);
            figure(img, x - s * 0.08, fy - s * 0.38, s * 0.62, main([0x4E, 0x7A, 0x46]), Hat::Crest, Gear::SpearShield, false, true);
        }
        // Rider on a great grey wolf.
        "wolf_rider" => {
            let fur = main([0x7A, 0x74, 0x6E]);
            for lx in [-0.3f32, -0.15, 0.18, 0.32] {
                orect(img, x + lx * s, fy - s * 0.26, s * 0.07, s * 0.26, shade(fur, 0.8), o * 0.8);
            }
            oell(img, x, fy - s * 0.34, s * 0.42, s * 0.16, fur, o);
            opoly(img, &[(x + s * 0.35, fy - s * 0.48), (x + s * 0.72, fy - s * 0.42), (x + s * 0.55, fy - s * 0.3), (x + s * 0.32, fy - s * 0.32)], fur, o);
            opoly(img, &[(x + s * 0.4, fy - s * 0.48), (x + s * 0.44, fy - s * 0.62), (x + s * 0.5, fy - s * 0.48)], fur, o * 0.7);
            disc(img, x + s * 0.52, fy - s * 0.43, 1.3, [0xF2, 0xC2, 0x32], 1.0);
            oline(img, (x - s * 0.4, fy - s * 0.36), (x - s * 0.58, fy - s * 0.5), s * 0.07, fur, o * 0.8);
            iconic(img, x - s * 0.06, fy - s * 0.36, s * 0.6, &crate::data::FigureDef { kind: "orc".into(), main: fig.trim.clone(), trim: None, accent: None, hair: None }, team, space);
        }
        // War beast: an elephant with four tusks and a tower on its back.
        "war_beast" => {
            let grey = main([0x9A, 0x96, 0x8E]);
            for lx in [-0.3f32, -0.1, 0.12, 0.3] {
                orect(img, x + lx * s - s * 0.07, fy - s * 0.3, s * 0.14, s * 0.3, shade(grey, 0.85), o);
            }
            oell(img, x, fy - s * 0.42, s * 0.45, s * 0.26, grey, o);
            orect(img, x - s * 0.24, fy - s * 0.95, s * 0.36, s * 0.32, WOOD_L, o);
            flag(img, x - s * 0.06, fy - s * 0.95, s * 0.25, trim([0xC9, 0x3A, 0x32]), o);
            odisc(img, x + s * 0.42, fy - s * 0.52, s * 0.2, grey, o);
            for dy in [0.0f32, 0.08] {
                stroke(img, (x + s * 0.48, fy - s * 0.42 + dy * s), (x + s * 0.7, fy - s * 0.5 + dy * s), (s * 0.04).max(1.0), WHITE, 1.0);
            }
            oline(img, (x + s * 0.58, fy - s * 0.48), (x + s * 0.62, fy - s * 0.12), s * 0.08, grey, o);
            disc(img, x + s * 0.46, fy - s * 0.58, 1.3, OUT, 1.0);
        }
        // Dark tower: a black spiked spire crowned with a fiery eye.
        "dark_tower" => {
            let stone = main([0x24, 0x22, 0x28]);
            opoly(img, &[(x - s * 0.32, fy), (x + s * 0.32, fy), (x + s * 0.16, fy - s * 0.85), (x - s * 0.16, fy - s * 0.85)], stone, o);
            for k in [-1.0f32, 1.0] {
                opoly(img, &[(x + k * s * 0.16, fy - s * 0.85), (x + k * s * 0.3, fy - s * 1.1), (x + k * s * 0.06, fy - s * 0.88)], stone, o);
            }
            let fire = accent([0xF2, 0x8A, 0x2A]);
            oell(img, x, fy - s * 0.98, s * 0.14, s * 0.08, fire, o * 0.6);
            ellipse(img, x, fy - s * 0.98, s * 0.09, s * 0.05, [0xFF, 0xD8, 0x5A], 1.0);
            stroke(img, (x, fy - s * 1.03), (x, fy - s * 0.93), (s * 0.025).max(1.0), OUT, 1.0);
        }
        // Four-legged walker: boxy body, forward head, four long legs.
        "walker_quad" => {
            let c = main([0xB8, 0xBC, 0xC4]);
            for lx in [-0.32f32, -0.16, 0.12, 0.28] {
                oline(img, (x + lx * s, fy - s * 0.5), (x + lx * s, fy - s * 0.06), s * 0.07, shade(c, 0.85), o);
                orect(img, x + lx * s - s * 0.06, fy - s * 0.06, s * 0.12, s * 0.06, shade(c, 0.7), o * 0.6);
            }
            orect(img, x - s * 0.42, fy - s * 0.78, s * 0.74, s * 0.3, c, o);
            oline(img, (x + s * 0.3, fy - s * 0.66), (x + s * 0.4, fy - s * 0.62), s * 0.08, shade(c, 0.8), o);
            opoly(img, &[(x + s * 0.38, fy - s * 0.76), (x + s * 0.62, fy - s * 0.72), (x + s * 0.62, fy - s * 0.54), (x + s * 0.38, fy - s * 0.5)], c, o);
            stroke(img, (x + s * 0.62, fy - s * 0.56), (x + s * 0.72, fy - s * 0.56), (s * 0.03).max(1.0), OUT, 1.0);
            rect(img, (x + s * 0.45) as i32, (fy - s * 0.69) as i32, (s * 0.12) as i32, (s * 0.03).max(1.0) as i32, OUT, 1.0);
        }
        // Two-legged walker: box head with chin guns on two bent legs.
        "walker_biped" => {
            let c = main([0xB8, 0xBC, 0xC4]);
            for k in [-1.0f32, 1.0] {
                oline(img, (x + k * s * 0.12, fy - s * 0.5), (x + k * s * 0.2, fy - s * 0.28), s * 0.06, shade(c, 0.85), o);
                oline(img, (x + k * s * 0.2, fy - s * 0.28), (x + k * s * 0.1, fy - s * 0.04), s * 0.06, shade(c, 0.85), o);
                orect(img, x + k * s * 0.1 - s * 0.08, fy - s * 0.05, s * 0.16, s * 0.05, shade(c, 0.7), o * 0.6);
            }
            opoly(img, &[(x - s * 0.24, fy - s * 0.82), (x + s * 0.3, fy - s * 0.8), (x + s * 0.34, fy - s * 0.58), (x - s * 0.24, fy - s * 0.52)], c, o);
            rect(img, (x + s * 0.06) as i32, (fy - s * 0.72) as i32, (s * 0.2) as i32, (s * 0.04).max(1.0) as i32, OUT, 1.0);
            oline(img, (x + s * 0.2, fy - s * 0.54), (x + s * 0.48, fy - s * 0.52), s * 0.04, shade(c, 0.7), o * 0.6);
        }
        // Six-legged walker: long body with a cannon on top.
        "walker_six" => {
            let c = main([0xD8, 0xD4, 0xC8]);
            for k in 0..6 {
                let lx = x - s * 0.42 + k as f32 * s * 0.17;
                oline(img, (lx, fy - s * 0.4), (lx + s * 0.04, fy - s * 0.04), s * 0.05, shade(c, 0.8), o * 0.8);
            }
            orect(img, x - s * 0.5, fy - s * 0.6, s * 1.0, s * 0.22, c, o);
            rect(img, (x - s * 0.5) as i32, (fy - s * 0.5) as i32, s as i32, (s * 0.04).max(1.0) as i32, trim([0x3F, 0x7F, 0xD6]), 1.0);
            oline(img, (x, fy - s * 0.64), (x + s * 0.3, fy - s * 0.95), s * 0.07, shade(c, 0.8), o);
        }
        // Wedge hover tank with a long cannon.
        "hover_wedge" => {
            let c = main([0xC9, 0xB8, 0x8E]);
            oell(img, x, fy - s * 0.1, s * 0.48, s * 0.06, [0x6C, 0xE0, 0xFF], o * 0.5);
            opoly(img, &[(x - s * 0.5, fy - s * 0.18), (x + s * 0.55, fy - s * 0.3), (x + s * 0.55, fy - s * 0.42), (x - s * 0.42, fy - s * 0.48)], c, o);
            rect(img, (x - s * 0.4) as i32, (fy - s * 0.34) as i32, (s * 0.8) as i32, (s * 0.04).max(1.0) as i32, trim([0x8A, 0x3A, 0x30]), 1.0);
            oell(img, x - s * 0.05, fy - s * 0.54, s * 0.2, s * 0.1, c, o);
            oline(img, (x + s * 0.1, fy - s * 0.55), (x + s * 0.7, fy - s * 0.62), s * 0.05, shade(c, 0.75), o);
        }
        // Hex-wing fighter: ball cockpit between two tall hexagonal wings.
        "fighter_hex" => {
            let c = main([0xA8, 0xAE, 0xB8]);
            let cy = fy - s * 0.45;
            for k in [-1.0f32, 1.0] {
                let wx = x + k * s * 0.42;
                let hexw: Vec<(f32, f32)> = (0..6)
                    .map(|i| {
                        let a = i as f32 * std::f32::consts::FRAC_PI_3 + std::f32::consts::FRAC_PI_6;
                        (wx + a.cos() * s * 0.14, cy + a.sin() * s * 0.4)
                    })
                    .collect();
                opoly(img, &hexw, [0x3A, 0x3E, 0x48], o);
                stroke(img, (wx, cy - s * 0.32), (wx, cy + s * 0.32), 1.0, c, 0.8);
                oline(img, (x + k * s * 0.12, cy), (wx, cy), s * 0.06, c, o);
            }
            odisc(img, x, cy, s * 0.15, c, o);
            odisc(img, x, cy, s * 0.07, [0x3A, 0x3E, 0x48], o * 0.4);
        }
        // X-wing fighter: long nose and four wings with cannons and coloured stripes.
        "fighter_x" => {
            let c = main([0xE8, 0xE6, 0xE0]);
            let stripe = trim([0xD9, 0x53, 0x4A]);
            let cy = fy - s * 0.45;
            for k in [-1.0f32, 1.0] {
                opoly(img, &[(x - s * 0.15, cy), (x - s * 0.05, cy), (x - s * 0.3, cy + k * s * 0.38), (x - s * 0.42, cy + k * s * 0.38)], c, o);
                rect(img, (x - s * 0.36) as i32, (cy + k * s * 0.28) as i32, (s * 0.06) as i32, (s * 0.04).max(1.0) as i32, stripe, 1.0);
                oline(img, (x - s * 0.42, cy + k * s * 0.4), (x + s * 0.12, cy + k * s * 0.4), s * 0.03, STEEL_D, o * 0.5);
            }
            opoly(img, &[(x - s * 0.4, cy - s * 0.07), (x + s * 0.55, cy - s * 0.02), (x + s * 0.55, cy + s * 0.02), (x - s * 0.4, cy + s * 0.07)], c, o);
            rect(img, (x + s * 0.1) as i32, (cy - s * 0.02) as i32, (s * 0.2) as i32, (s * 0.04).max(1.0) as i32, stripe, 1.0);
            odisc(img, x - s * 0.12, cy - s * 0.06, s * 0.05, [0x3A, 0x4E, 0x70], o * 0.4);
        }
        // Wedge capital ship with a bridge tower (stripes optional).
        "wedge_ship" => {
            let c = main([0xC8, 0xCC, 0xD2]);
            let cy = fy - s * 0.38;
            opoly(img, &[(x + s * 0.65, cy), (x - s * 0.5, cy - s * 0.28), (x - s * 0.5, cy + s * 0.22)], c, o);
            stroke(img, (x + s * 0.6, cy), (x - s * 0.45, cy), 1.0, shade(c, 0.75), 1.0);
            if let Some(t) = &fig.trim {
                let st = hex_col(&Some(t.clone()), [0xD9, 0x53, 0x4A]);
                stroke(img, (x + s * 0.4, cy - s * 0.05), (x - s * 0.3, cy - s * 0.2), (s * 0.05).max(1.0), st, 1.0);
            }
            orect(img, x - s * 0.42, cy - s * 0.46, s * 0.16, s * 0.2, c, o);
            orect(img, x - s * 0.5, cy - s * 0.5, s * 0.32, s * 0.06, c, o * 0.7);
            for k in 0..3 {
                disc(img, x - s * 0.5, cy + s * (-0.12 + k as f32 * 0.12), s * 0.04, [0x8F, 0xD3, 0xFF], 1.0);
            }
        }
        // Spherical battle station with a trench and a dish.
        "sphere_station" => {
            let c = main([0x9A, 0x9E, 0xA6]);
            let (cx, cy) = (x, fy - s * 0.45);
            odisc(img, cx, cy, s * 0.42, c, o);
            disc(img, cx - s * 0.08, cy - s * 0.1, s * 0.3, shade(c, 1.1), 0.5);
            stroke(img, (cx - s * 0.42, cy + s * 0.02), (cx + s * 0.42, cy + s * 0.02), (s * 0.03).max(1.0), shade(c, 0.6), 1.0);
            odisc(img, cx + s * 0.15, cy - s * 0.18, s * 0.11, shade(c, 0.8), o * 0.5);
            disc(img, cx + s * 0.15, cy - s * 0.18, s * 0.03, accent([0x6F, 0xE0, 0x6A]), 1.0);
        }
        // Ring ship: a broad ring around a central sphere.
        "ring_ship" => {
            let c = main([0xC9, 0xB8, 0x8E]);
            let (cx, cy) = (x, fy - s * 0.4);
            oell(img, cx, cy, s * 0.6, s * 0.24, c, o);
            ellipse(img, cx, cy, s * 0.36, s * 0.12, [0x1E, 0x2A, 0x4A], 1.0);
            opoly(img, &[(cx + s * 0.3, cy - s * 0.04), (cx + s * 0.36, cy - s * 0.12), (cx + s * 0.36, cy + s * 0.12), (cx + s * 0.3, cy + s * 0.04)], c, 0.0);
            odisc(img, cx, cy, s * 0.17, shade(c, 0.9), o);
        }
        // Droid fighter: a narrow head between two bat-like wings.
        "droid_fighter" => {
            let c = main([0x9A, 0x6A, 0x52]);
            let cy = fy - s * 0.45;
            for k in [-1.0f32, 1.0] {
                opoly(img, &[(x + k * s * 0.08, cy - s * 0.05), (x + k * s * 0.6, cy - s * 0.25), (x + k * s * 0.5, cy + s * 0.05), (x + k * s * 0.3, cy + s * 0.15)], c, o);
            }
            oell(img, x, cy, s * 0.1, s * 0.2, shade(c, 1.2), o);
            disc(img, x - s * 0.03, cy - s * 0.08, (s * 0.03).max(1.0), [0xF2, 0x8A, 0x2A], 1.0);
            disc(img, x + s * 0.03, cy - s * 0.08, (s * 0.03).max(1.0), [0xF2, 0x8A, 0x2A], 1.0);
        }
        _ => return false,
    }
    true
}
