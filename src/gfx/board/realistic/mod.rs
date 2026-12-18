//! "Realistyczny" (realistic) set: the board as an aerial photograph lit from the north-west, and
//! units as painted miniatures on round bases. Ground materials are computed per pixel from noise in
//! whole-map coordinates, so meadows, fields, woods and rock run continuously across hex edges;
//! different terrains meet by mixing both materials in a ragged band.

mod units;

use super::prim::*;
use super::{HexEnv, Pencils, Style};
use crate::data::{ArtEra, CampaignTheme, TerrainType};
use crate::game::{GameState, Side, Unit};
use crate::hex::Hex;
use image::RgbaImage;

const SQ3: f32 = 1.732_050_8;

// ------------------------------------------------------------------ noise

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn vnoise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - x0), smooth(y - y0));
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = h01(ix, iy, seed);
    let b = h01(ix + 1, iy, seed);
    let c = h01(ix, iy + 1, seed);
    let d = h01(ix + 1, iy + 1, seed);
    let top = a + (b - a) * fx;
    let bot = c + (d - c) * fx;
    top + (bot - top) * fy
}

pub(super) fn fbm(x: f32, y: f32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for i in 0..octaves {
        sum += vnoise(
            x * freq + i as f32 * 17.3,
            y * freq - i as f32 * 9.1,
            seed.wrapping_add(i * 101),
        ) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm
}

fn ridged(x: f32, y: f32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for i in 0..4 {
        let n = 1.0 - (2.0 * vnoise(x * freq, y * freq, seed.wrapping_add(i * 37)) - 1.0).abs();
        sum += n * n * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.1;
    }
    sum / norm
}

// ------------------------------------------------------------------ world geometry

/// Hex centre in whole-map units of the hex radius.
fn hex_world(h: Hex) -> (f32, f32) {
    (
        h.col as f32 * 1.5,
        (h.row as f32 + 0.5 * (h.col & 1) as f32) * SQ3,
    )
}

/// Distance from (u, v) to segment a–b.
fn seg_d(u: f32, v: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let l2 = vx * vx + vy * vy;
    let t = if l2 > 0.0 {
        (((u - a.0) * vx + (v - a.1) * vy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((u - a.0 - vx * t).powi(2) + (v - a.1 - vy * t).powi(2)).sqrt()
}

/// Edge midpoint of the hex at `c` (world units) toward neighbour direction `dir`.
fn world_edge_mid(c: (f32, f32), dir: usize) -> (f32, f32) {
    edge_mid(c.0, c.1, 1.04, dir)
}

// ------------------------------------------------------------------ materials

const LIGHT: (f32, f32, f32) = (-0.5, -0.62, 0.6);

/// Relief height (in hex-radius units) used for hill shading.
fn height(t: TerrainType, theme: CampaignTheme, u: f32, v: f32) -> f32 {
    use TerrainType::*;
    if theme == CampaignTheme::Space {
        return 0.0;
    }
    match t {
        Hill if theme == CampaignTheme::Desert => {
            let dir = u * 0.8 + v * 0.6;
            0.22 * ((dir * 3.2 + fbm(u * 0.7, v * 0.7, 51, 3) * 4.0).sin() * 0.5 + 0.5).powf(1.6)
        }
        Hill => 0.5 * fbm(u * 0.75, v * 0.75, 21, 3),
        Mountain => 0.9 * ridged(u * 1.2, v * 1.2, 33),
        Forest | Swamp | Water | River => 0.02 * fbm(u * 3.0, v * 3.0, 5, 2),
        _ => 0.05 * fbm(u * 2.0, v * 2.0, 5, 3),
    }
}

/// Lambert relief shading factor for the surface at (u, v) (1.0 = flat ground).
fn relief(t: TerrainType, theme: CampaignTheme, u: f32, v: f32) -> f32 {
    if theme == CampaignTheme::Space {
        return 1.0;
    }
    if !matches!(t, TerrainType::Hill | TerrainType::Mountain) {
        // Gentle undulation only: one noise sample instead of a full gradient.
        return 0.96 + 0.08 * vnoise(u * 2.0, v * 2.0, 5);
    }
    let e = 0.02;
    let dx = (height(t, theme, u + e, v) - height(t, theme, u - e, v)) / (2.0 * e);
    let dy = (height(t, theme, u, v + e) - height(t, theme, u, v - e)) / (2.0 * e);
    let n = (-dx, -dy, 1.0);
    let len = (n.0 * n.0 + n.1 * n.1 + 1.0f32).sqrt();
    let l_len = (LIGHT.0 * LIGHT.0 + LIGHT.1 * LIGHT.1 + LIGHT.2 * LIGHT.2).sqrt();
    let d = (n.0 * LIGHT.0 + n.1 * LIGHT.1 + n.2 * LIGHT.2) / (len * l_len);
    let flat = LIGHT.2 / l_len;
    (1.0 + (d / flat - 1.0) * 0.7).clamp(0.5, 1.35)
}

fn grass(u: f32, v: f32) -> C {
    let n1 = fbm(u * 1.3, v * 1.3, 11, 4);
    let n2 = fbm(u * 7.0, v * 7.0, 12, 2);
    let c = mix([0x5A, 0x76, 0x38], [0x80, 0x8C, 0x48], n1);
    mix(c, [0x46, 0x60, 0x2E], (n2 - 0.4).max(0.0) * 0.8)
}

/// Patchwork farmland on a slanted whole-map grid (only where the farmland mask is high).
fn farmland(u: f32, v: f32, era: ArtEra) -> Option<C> {
    let threshold = if era == ArtEra::Ancient { 0.62 } else { 0.55 };
    if fbm(u * 0.35, v * 0.35, 77, 3) < threshold || matches!(era, ArtEra::SciFi | ArtEra::Fantasy) {
        return None;
    }
    let (s, c) = (0.38f32.sin(), 0.38f32.cos());
    let (p, q) = (u * c - v * s, u * s + v * c);
    let (fp, fq) = (p * 1.4, q * 0.8);
    let (cp, cq) = (fp.floor() as i32, fq.floor() as i32);
    let (rp, rq) = (fp - fp.floor(), fq - fq.floor());
    if rp < 0.04 || rq < 0.06 {
        return Some([0x3E, 0x52, 0x2A]); // hedgerow
    }
    let crop = hash(cp, cq, 99) % 5;
    let grain = fbm(u * 9.0, v * 9.0, 13, 2) * 0.18;
    Some(match crop {
        0 => shade(
            mix([0xB4, 0xA0, 0x5A], [0xC8, 0xB4, 0x6A], grain * 3.0),
            1.0,
        ),
        1 => mix([0x6C, 0x8A, 0x3C], [0x7E, 0x96, 0x48], grain * 3.0),
        2 => {
            let furrow = ((p * 60.0).sin() * 0.5 + 0.5) * 0.25;
            shade([0x7A, 0x62, 0x46], 0.9 + furrow)
        }
        3 => mix([0xA2, 0xA2, 0x5C], [0x92, 0x9A, 0x52], grain * 3.0),
        _ => grass(u, v),
    })
}

/// Ground colour of terrain `t` at whole-map point (u, v), before relief shading.
fn ground(t: TerrainType, theme: CampaignTheme, era: ArtEra, u: f32, v: f32) -> C {
    use TerrainType::*;
    let fine = (fbm(u * 18.0, v * 18.0, 3, 2) - 0.5) * 0.14;
    let tex = |c: C| shade(c, 1.0 + fine);
    match theme {
        CampaignTheme::Space => {
            let neb = fbm(u * 0.6, v * 0.6, 61, 4);
            let mut c = mix([0x03, 0x05, 0x0B], [0x0E, 0x10, 0x22], neb * 0.6);
            if t == Hill {
                let n = fbm(u * 1.5, v * 1.5, 62, 5);
                c = mix(
                    c,
                    mix([0x6A, 0x3A, 0x8A], [0x2E, 0x8A, 0x9A], fbm(u, v, 63, 2)),
                    (n - 0.35).max(0.0) * 1.4,
                );
            }
            if t == Swamp {
                let n = fbm(u * 2.0, v * 2.0, 64, 4);
                c = mix(c, [0x2A, 0x7A, 0x6A], (n - 0.45).max(0.0) * 1.2);
            }
            if t == Water {
                c = shade(c, 0.6);
            }
            c
        }
        CampaignTheme::Desert => {
            let base = mix(
                [0xC6, 0xA2, 0x6C],
                [0xD6, 0xB6, 0x7E],
                fbm(u * 0.9, v * 0.9, 41, 4),
            );
            let ripple =
                ((u * 0.6 + v * 0.8) * 26.0 + fbm(u * 2.0, v * 2.0, 42, 3) * 10.0).sin() * 0.04;
            match t {
                Water => mix(
                    [0x2E, 0x5E, 0x74],
                    [0x3E, 0x7A, 0x8A],
                    fbm(u * 2.0, v * 2.0, 43, 3),
                ),
                Mountain => tex(mix(
                    [0x8A, 0x5E, 0x40],
                    [0xA8, 0x74, 0x4E],
                    ridged(u * 2.0, v * 2.0, 44),
                )),
                Swamp => tex(mix(
                    base,
                    [0xE2, 0xDC, 0xC8],
                    (fbm(u * 3.0, v * 3.0, 45, 3) - 0.4).max(0.0) * 1.5,
                )),
                Forest => tex(mix(base, [0x9A, 0x8A, 0x52], 0.35)),
                _ => shade(base, 1.0 + ripple + fine * 0.5),
            }
        }
        CampaignTheme::Land => match t {
            Clear | Road | Airfield => tex(farmland(u, v, era).unwrap_or_else(|| grass(u, v))),
            River | Bridge | Town | City | Fort => tex(grass(u, v)),
            Forest => tex(mix(grass(u, v), [0x34, 0x46, 0x26], 0.45)),
            Hill => tex(mix(
                grass(u, v),
                [0x8E, 0x8A, 0x56],
                0.12 + fbm(u * 1.2, v * 1.2, 15, 3) * 0.25,
            )),
            Mountain => {
                let h = height(t, theme, u, v) / 0.9;
                let rock = mix(
                    [0x6A, 0x66, 0x5E],
                    [0x86, 0x80, 0x74],
                    fbm(u * 5.0, v * 5.0, 16, 3),
                );
                let low = mix(rock, [0x6A, 0x74, 0x4A], ((0.35 - h) * 3.0).clamp(0.0, 1.0));
                let snow =
                    ((h - 0.62) * 6.0 + (fbm(u * 6.0, v * 6.0, 17, 2) - 0.5)).clamp(0.0, 1.0);
                tex(mix(low, [0xEE, 0xF0, 0xF2], snow))
            }
            Swamp => {
                let pool = fbm(u * 2.6, v * 2.6, 18, 4);
                if pool > 0.6 {
                    mix(
                        [0x3A, 0x56, 0x5A],
                        [0x6E, 0x8E, 0x94],
                        ((pool - 0.6) * 3.0).min(0.6),
                    )
                } else {
                    tex(mix(
                        [0x46, 0x56, 0x34],
                        [0x5C, 0x66, 0x3A],
                        fbm(u * 5.0, v * 5.0, 19, 2),
                    ))
                }
            }
            Water => mix(
                [0x22, 0x46, 0x5C],
                [0x34, 0x64, 0x7A],
                fbm(u * 1.5, v * 1.5, 20, 4),
            ),
        },
    }
}

fn is_water_like(t: TerrainType) -> bool {
    matches!(
        t,
        TerrainType::River | TerrainType::Water | TerrainType::Bridge
    )
}

fn is_road_like(t: TerrainType) -> bool {
    matches!(
        t,
        TerrainType::Road
            | TerrainType::Bridge
            | TerrainType::Town
            | TerrainType::City
            | TerrainType::Fort
            | TerrainType::Airfield
    )
}

// ------------------------------------------------------------------ objects

/// Lambert-shaded sphere (tree crowns, rocks, domes).
pub(super) fn sphere(img: &mut RgbaImage, x: f32, y: f32, rad: f32, base: C, spec: f32) {
    let l = {
        let n = (LIGHT.0 * LIGHT.0 + LIGHT.1 * LIGHT.1 + LIGHT.2 * LIGHT.2).sqrt();
        (LIGHT.0 / n, LIGHT.1 / n, LIGHT.2 / n)
    };
    for py in (y - rad).floor() as i32..=(y + rad).ceil() as i32 {
        for px in (x - rad).floor() as i32..=(x + rad).ceil() as i32 {
            let (dx, dy) = ((px as f32 + 0.5 - x) / rad, (py as f32 + 0.5 - y) / rad);
            let d2 = dx * dx + dy * dy;
            if d2 > 1.0 {
                continue;
            }
            let nz = (1.0 - d2).sqrt();
            let lam = (dx * l.0 + dy * l.1 + nz * l.2).max(0.0);
            let mut c = shade(base, 0.38 + 0.85 * lam);
            if spec > 0.0 {
                let s = lam.powf(18.0) * spec;
                c = mix(c, [0xFF, 0xFF, 0xF6], s.min(1.0));
            }
            blend(img, px, py, c, 1.0);
        }
    }
}

fn tree_crown(img: &mut RgbaImage, x: f32, y: f32, rad: f32, seed: u32, autumn: bool) {
    let tones: [C; 4] = if autumn {
        [
            [0x5A, 0x6A, 0x2E],
            [0x7A, 0x6A, 0x2A],
            [0x4A, 0x5E, 0x2C],
            [0x6A, 0x5A, 0x28],
        ]
    } else {
        [
            [0x3E, 0x5A, 0x2A],
            [0x4A, 0x66, 0x30],
            [0x36, 0x52, 0x28],
            [0x52, 0x6E, 0x34],
        ]
    };
    let c = tones[(seed % 4) as usize];
    sphere(img, x, y, rad, c, 0.0);
    // Leafy lumps on the crown.
    for k in 0..3 {
        let a = (seed.wrapping_mul(7) + k * 2) as f32;
        let (ox, oy) = (a.cos() * rad * 0.45, a.sin() * rad * 0.45);
        sphere(img, x + ox, y + oy, rad * 0.5, shade(c, 1.05), 0.0);
    }
}

fn palm_top(img: &mut RgbaImage, x: f32, y: f32, rad: f32) {
    for k in 0..9 {
        let a = k as f32 * 0.698;
        let tip = (x + a.cos() * rad, y + a.sin() * rad);
        stroke(
            img,
            (x + 1.5, y + 2.0),
            (tip.0 + 1.5, tip.1 + 2.0),
            (rad * 0.22).max(1.0),
            [0x10, 0x14, 0x0C],
            0.35,
        );
        stroke(
            img,
            (x, y),
            tip,
            (rad * 0.2).max(1.0),
            [0x4A, 0x6E, 0x2E],
            1.0,
        );
        stroke(
            img,
            (x, y),
            ((x + tip.0) / 2.0, (y + tip.1) / 2.0),
            (rad * 0.08).max(1.0),
            [0x6E, 0x8E, 0x3E],
            1.0,
        );
    }
    disc(img, x, y, rad * 0.18, [0x5A, 0x44, 0x2A], 1.0);
}

/// A house seen from above: gabled roof (lit and shaded halves), ridge and cast shadow.
fn roof(img: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, angle: f32, col: C) {
    let (c, s) = (angle.cos(), angle.sin());
    let corner = |dx: f32, dy: f32| (x + dx * c - dy * s, y + dx * s + dy * c);
    let shadow: Vec<(f32, f32)> = [(-w, -h), (w, -h), (w, h), (-w, h)]
        .iter()
        .map(|&(a, b)| {
            let p = corner(a, b);
            (p.0 + w * 0.35, p.1 + w * 0.4)
        })
        .collect();
    polygon(img, &shadow, [0x10, 0x12, 0x0C], 0.4);
    let half_a = [
        corner(-w, -h),
        corner(w, -h),
        corner(w, 0.0),
        corner(-w, 0.0),
    ];
    let half_b = [corner(-w, 0.0), corner(w, 0.0), corner(w, h), corner(-w, h)];
    // Which half faces the light (north-west) depends on the roof's angle.
    let lit_first = (-s) * LIGHT.0 + c * LIGHT.1 < 0.0;
    polygon(
        img,
        &half_a,
        shade(col, if lit_first { 1.18 } else { 0.78 }),
        1.0,
    );
    polygon(
        img,
        &half_b,
        shade(col, if lit_first { 0.78 } else { 1.18 }),
        1.0,
    );
    stroke(
        img,
        corner(-w, 0.0),
        corner(w, 0.0),
        1.0,
        shade(col, 0.6),
        0.9,
    );
    for k in 1..4 {
        let t = -w + k as f32 * w / 2.0;
        stroke(
            img,
            corner(t, -h),
            corner(t, h),
            1.0,
            shade(col, 0.85),
            0.25,
        );
    }
}

fn roof_colour(era: ArtEra, k: u32) -> C {
    match era {
        ArtEra::Ancient | ArtEra::Gunpowder => {
            [[0xA6, 0x5A, 0x3E], [0x8E, 0x4A, 0x34], [0xB4, 0x6A, 0x46]][k as usize % 3]
        }
        ArtEra::Industrial => {
            [[0x5E, 0x62, 0x68], [0x8A, 0x4A, 0x3A], [0x6E, 0x6A, 0x66]][k as usize % 3]
        }
        ArtEra::Fantasy => {
            [[0xB8, 0x9A, 0x5A], [0x9A, 0x7E, 0x4A], [0x8E, 0x4A, 0x34]][k as usize % 3]
        }
        ArtEra::SciFi => {
            [[0xC8, 0xCC, 0xD2], [0x9A, 0xA0, 0xA8], [0xB0, 0xB6, 0xBE]][k as usize % 3]
        }
    }
}

// ------------------------------------------------------------------ style

pub(super) struct Realistic;

impl Realistic {
    #[allow(clippy::too_many_arguments)]
    fn paint_pixels(
        &self,
        img: &mut RgbaImage,
        cx: i32,
        cy: i32,
        r: f32,
        env: &HexEnv,
        era: ArtEra,
    ) {
        let hw = hex_world(env.hex);
        let theme = env.theme;
        let t = env.terrain;
        // Linear features in world units.
        let link_dirs = |pred: &dyn Fn(TerrainType) -> bool| -> Vec<usize> {
            (0..6)
                .filter(|&d| env.nbs[d].map(pred).unwrap_or(false))
                .collect()
        };
        let river_segs: Vec<((f32, f32), (f32, f32))> =
            if matches!(t, TerrainType::River | TerrainType::Bridge) {
                let d = link_dirs(&is_water_like);
                if d.is_empty() {
                    vec![(world_edge_mid(hw, 3), world_edge_mid(hw, 0))]
                } else {
                    d.iter().map(|&k| (hw, world_edge_mid(hw, k))).collect()
                }
            } else {
                Vec::new()
            };
        let hub = matches!(
            t,
            TerrainType::Town | TerrainType::City | TerrainType::Fort | TerrainType::Airfield
        );
        let road_segs: Vec<((f32, f32), (f32, f32))> = if t == TerrainType::Bridge {
            let d = link_dirs(&|n| is_road_like(n) && n != TerrainType::Bridge);
            if d.is_empty() {
                // No road leads here: a short crossing square to the river's course.
                let (a, b) = river_segs
                    .first()
                    .copied()
                    .unwrap_or((hw, world_edge_mid(hw, 0)));
                let (vx, vy) = (b.0 - a.0, b.1 - a.1);
                let len = (vx * vx + vy * vy).sqrt().max(0.01);
                let (px, py) = (-vy / len * 0.45, vx / len * 0.45);
                vec![((hw.0 - px, hw.1 - py), (hw.0 + px, hw.1 + py))]
            } else if d.len() == 1 {
                let e = world_edge_mid(hw, d[0]);
                vec![(e, (2.0 * hw.0 - e.0, 2.0 * hw.1 - e.1))]
            } else {
                d.iter().map(|&k| (hw, world_edge_mid(hw, k))).collect()
            }
        } else if is_road_like(t) {
            link_dirs(&|n| {
                matches!(n, TerrainType::Road | TerrainType::Bridge) || (!hub && is_road_like(n))
            })
            .iter()
            .map(|&k| {
                let e = world_edge_mid(hw, k);
                let s = if hub {
                    (hw.0 + (e.0 - hw.0) * 0.4, hw.1 + (e.1 - hw.1) * 0.4)
                } else {
                    hw
                };
                (s, e)
            })
            .collect()
        } else {
            Vec::new()
        };
        let land_edges: Vec<usize> = if t == TerrainType::Water {
            link_dirs(&|n| !is_water_like(n))
        } else {
            Vec::new()
        };
        let h = 0.866_025_4f32;

        for_hex_pixels(cx, cy, r + 0.6, |x, y, dx, dy| {
            let (lu, lv) = (dx / r, dy / r);
            let (u, v) = (hw.0 + lu, hw.1 + lv);
            let mut c = shade(ground(t, theme, era, u, v), relief(t, theme, u, v));

            // Ragged mix with the neighbour's own material along edges facing another terrain.
            let mut best = (f32::MAX, 0usize);
            for e in 0..6 {
                let a = (30.0 + 60.0 * e as f32).to_radians();
                let d = h - (lu * a.cos() + lv * a.sin());
                if d < best.0 {
                    best = (d, e);
                }
            }
            let dir = DIR_EDGE.iter().position(|&e| e == best.1).unwrap_or(0);
            if let Some(nt) = env.nbs[dir] {
                if nt != t && !is_water_like(nt) && !is_water_like(t) {
                    let reach = 0.28 * (0.5 + fbm(u * 4.0, v * 4.0, 808, 3));
                    if best.0 < reach {
                        let nc = shade(ground(nt, theme, era, u, v), relief(nt, theme, u, v));
                        let k = 0.5 * (1.0 - best.0 / reach).powf(1.5);
                        c = mix(c, nc, k);
                    }
                }
            }

            // Shoreline: sand, surf and shallows along edges that face land.
            if t == TerrainType::Water && theme != CampaignTheme::Space {
                let mut shore = f32::MAX;
                for &d in &land_edges {
                    let e = DIR_EDGE[d];
                    let a = (30.0 + 60.0 * e as f32).to_radians();
                    shore = shore.min(h - (lu * a.cos() + lv * a.sin()));
                }
                let wob = (fbm(u * 5.0, v * 5.0, 31, 3) - 0.5) * 0.08;
                let s = shore + wob;
                if s < 0.07 {
                    c = mix(
                        [0xC2, 0xB0, 0x82],
                        [0xD4, 0xC4, 0x96],
                        fbm(u * 12.0, v * 12.0, 32, 2),
                    );
                } else if s < 0.11 {
                    c = mix(c, [0xF2, 0xF4, 0xF2], 0.75);
                } else if s < 0.3 {
                    c = mix(c, [0x4E, 0x8A, 0x92], (0.3 - s) * 2.5);
                }
                let glint = h01(x, y, 5);
                if glint > 0.996 {
                    c = mix(c, [0xFF, 0xFF, 0xFF], 0.7);
                }
            }

            // River ribbon with muddy banks; the meander is noise in map coordinates, so it lines up
            // across hex edges.
            let mut river_d = f32::MAX;
            if !river_segs.is_empty() {
                let mu = (fbm(u * 1.2, v * 1.2, 46, 2) - 0.5) * 0.5;
                let mv = (fbm(u * 1.2 + 7.0, v * 1.2, 47, 2) - 0.5) * 0.5;
                let wob = (fbm(u * 6.0, v * 6.0, 41, 2) - 0.5) * 0.05;
                let d = river_segs
                    .iter()
                    .map(|&(a, b)| seg_d(u + mu, v + mv, a, b))
                    .fold(f32::MAX, f32::min)
                    + wob;
                river_d = d;
                if theme == CampaignTheme::Space {
                    // An ion stream: a glowing, turbulent band.
                    let turb = fbm(u * 4.0, v * 4.0, 48, 3);
                    let g = ((0.38 - d) / 0.38).clamp(0.0, 1.0).powf(1.3) * (0.4 + turb);
                    c = mix(c, [0x5A, 0x8E, 0xE8], (g * 0.8).min(0.85));
                    if d < 0.03 {
                        c = mix(c, [0xD8, 0xE8, 0xFF], 0.6);
                    }
                } else if d < 0.15 {
                    let flow = (fbm(u * 3.0 + v * 9.0, v * 3.0, 42, 2) - 0.5) * 0.12;
                    c = shade(
                        mix([0x2C, 0x52, 0x64], [0x3E, 0x6C, 0x7E], (0.15 - d) * 4.0),
                        1.0 + flow,
                    );
                } else if d < 0.21 {
                    c = mix(c, [0x5A, 0x4E, 0x38], 0.75);
                } else if d < 0.3 {
                    c = mix(c, [0x3E, 0x56, 0x2C], 0.4);
                }
            }

            // Roads: dirt (or paving in industrial towns) with wheel ruts.
            if !road_segs.is_empty() {
                let d = road_segs
                    .iter()
                    .map(|&(a, b)| seg_d(u, v, a, b))
                    .fold(f32::MAX, f32::min);
                if theme == CampaignTheme::Space {
                    if d < 0.03 && h01(x / 4, y / 4, 8) > 0.6 {
                        c = mix(c, [0x8A, 0xC8, 0xFF], 0.7);
                    }
                } else if d < 0.075 {
                    let paved = era == ArtEra::Industrial && hub;
                    let base = if paved {
                        [0x6E, 0x6A, 0x66]
                    } else if theme == CampaignTheme::Desert {
                        [0xB8, 0x9A, 0x6A]
                    } else {
                        [0x8A, 0x76, 0x56]
                    };
                    c = shade(base, 0.95 + (fbm(u * 20.0, v * 20.0, 43, 2) - 0.5) * 0.2);
                    if !paved && (d - 0.03).abs() < 0.008 {
                        c = shade(c, 0.8);
                    }
                    if t == TerrainType::Bridge && river_d < 0.24 {
                        // Deck over the water: planks or stone, with a dark parapet line.
                        let deck = if era == ArtEra::Industrial || era == ArtEra::SciFi {
                            [0x8A, 0x86, 0x80]
                        } else {
                            [0x9A, 0x80, 0x5E]
                        };
                        c = shade(deck, 0.95 + (fbm(u * 30.0, v * 4.0, 44, 1) - 0.5) * 0.2);
                        if d > 0.06 {
                            c = shade(deck, 0.55);
                        }
                    }
                } else if d < 0.09 {
                    c = if t == TerrainType::Bridge && river_d < 0.24 {
                        mix(c, [0x08, 0x10, 0x14], 0.5)
                    } else {
                        mix(c, [0x4A, 0x46, 0x34], 0.35)
                    };
                }
            }
            put(img, x, y, c);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_objects(
        &self,
        img: &mut RgbaImage,
        cx: i32,
        cy: i32,
        r: f32,
        env: &HexEnv,
        era: ArtEra,
    ) {
        use TerrainType::*;
        let (fx, fy) = (cx as f32, cy as f32);
        let hw = hex_world(env.hex);
        let theme = env.theme;
        let t = env.terrain;
        let to_px = |u: f32, v: f32| (fx + (u - hw.0) * r, fy + (v - hw.1) * r);

        // Whole-map scattered objects (trees, asteroids, palms) — every tile draws every object whose
        // footprint touches it, so objects crossing hex edges are never cut in half.
        let owner_terrain = |u: f32, v: f32| -> Option<TerrainType> {
            // Jitter the sample point so woods and groves end in ragged, natural edges.
            let u = u + (fbm(u * 2.2, v * 2.2, 801, 2) - 0.5) * 1.3;
            let v = v + (fbm(u * 2.2 + 3.0, v * 2.2, 802, 2) - 0.5) * 1.3;
            let mut best = ((u - hw.0).powi(2) + (v - hw.1).powi(2), Some(t));
            for (d, nb) in env.hex.neighbors().iter().enumerate() {
                let c = hex_world(*nb);
                let dd = (u - c.0).powi(2) + (v - c.1).powi(2);
                if dd < best.0 {
                    best = (dd, env.nbs[d]);
                }
            }
            best.1
        };
        let scatter =
            |cell: f32, wanted: TerrainType, density: f32, seed: u32| -> Vec<(f32, f32, u32)> {
                let mut out = Vec::new();
                let (u0, u1) = (
                    ((hw.0 - 1.3) / cell).floor() as i32,
                    ((hw.0 + 1.3) / cell).ceil() as i32,
                );
                let (v0, v1) = (
                    ((hw.1 - 1.3) / cell).floor() as i32,
                    ((hw.1 + 1.3) / cell).ceil() as i32,
                );
                for gu in u0..=u1 {
                    for gv in v0..=v1 {
                        let hh = hash(gu, gv, seed);
                        if (hh & 0xFFFF) as f32 / 65_536.0 > density {
                            continue;
                        }
                        let u = (gu as f32 + h01(gu, gv, seed + 1)) * cell;
                        let v = (gv as f32 + h01(gu, gv, seed + 2)) * cell;
                        if owner_terrain(u, v) == Some(wanted) {
                            out.push((u, v, hh));
                        }
                    }
                }
                out.sort_by(|a, b| a.1.total_cmp(&b.1));
                out
            };

        match (theme, t) {
            (CampaignTheme::Space, Forest) => {
                for (u, v, hh) in scatter(0.3, Forest, 0.55, 71) {
                    let (x, y) = to_px(u, v);
                    let rad = r * (0.06 + (hh % 100) as f32 / 100.0 * 0.07);
                    disc(
                        img,
                        x + rad * 0.3,
                        y + rad * 0.35,
                        rad,
                        [0x00, 0x00, 0x00],
                        0.4,
                    );
                    sphere(img, x, y, rad, [0x6A, 0x62, 0x58], 0.2);
                    disc(
                        img,
                        x + rad * 0.25,
                        y + rad * 0.15,
                        rad * 0.25,
                        [0x3E, 0x3A, 0x34],
                        0.7,
                    );
                }
            }
            (CampaignTheme::Space, Mountain) => {
                let (x, y, rad) = (fx, fy, r * 0.42);
                disc(img, x, y, rad * 1.12, [0x6E, 0xB0, 0xE8], 0.25);
                sphere(img, x, y, rad, [0xB0, 0x7A, 0x52], 0.15);
                for k in 0..3 {
                    let yy = y - rad * 0.4 + k as f32 * rad * 0.35;
                    stroke(
                        img,
                        (x - rad * 0.8, yy),
                        (x + rad * 0.8, yy + rad * 0.05),
                        (rad * 0.08).max(1.0),
                        [0x8A, 0x5A, 0x3A],
                        0.35,
                    );
                }
            }
            (CampaignTheme::Space, Town | City | Fort | Airfield) => {
                let rad = r * if t == City { 0.34 } else { 0.26 };
                for k in 0..6 {
                    let a = k as f32 * 1.047;
                    stroke(
                        img,
                        (fx, fy),
                        (fx + a.cos() * rad * 1.3, fy + a.sin() * rad * 1.3),
                        (r * 0.03).max(1.0),
                        [0x8A, 0x92, 0x9C],
                        1.0,
                    );
                }
                sphere(img, fx, fy, rad * 0.6, [0xB8, 0xBE, 0xC6], 0.5);
                for k in 0..6 {
                    let a = k as f32 * 1.047 + 0.5;
                    disc(
                        img,
                        fx + a.cos() * rad * 1.3,
                        fy + a.sin() * rad * 1.3,
                        (r * 0.03).max(1.2),
                        [0xFF, 0xD8, 0x7A],
                        1.0,
                    );
                }
            }
            (CampaignTheme::Space, _) => {
                for_hex_pixels(cx, cy, r, |x, y, _, _| {
                    let s = h01(x + env.hex.col * 131, y + env.hex.row * 71, 2);
                    if s > 0.994 {
                        blend(img, x, y, [0xE8, 0xEC, 0xFF], (s - 0.994) * 160.0);
                    }
                });
            }
            (CampaignTheme::Desert, Forest) => {
                if env.variant.is_multiple_of(2) {
                    let (ox, oy) = (
                        (h01(env.hex.col, env.hex.row, 74) - 0.5) * r * 0.5,
                        (h01(env.hex.col, env.hex.row, 75) - 0.5) * r * 0.4,
                    );
                    let pond = (fx + ox, fy + oy);
                    ellipse(
                        img,
                        pond.0,
                        pond.1,
                        r * 0.34,
                        r * 0.2,
                        [0x8A, 0x86, 0x52],
                        0.6,
                    );
                    ellipse(
                        img,
                        pond.0,
                        pond.1,
                        r * 0.28,
                        r * 0.15,
                        [0x3E, 0x6E, 0x6A],
                        1.0,
                    );
                    ellipse(
                        img,
                        pond.0 - r * 0.05,
                        pond.1 - r * 0.03,
                        r * 0.18,
                        r * 0.07,
                        [0x5E, 0x8E, 0x86],
                        0.8,
                    );
                }
            }
            (_, Clear) if env.variant == 1 && theme == CampaignTheme::Land => {
                // A few solitary trees and a bush line.
                for (px, py) in scatter_seeded(env.hex, 11, 3, 0.55, r, 0.3) {
                    let rad = r * 0.08;
                    disc(
                        img,
                        fx + px + rad * 0.45,
                        fy + py + rad * 0.55,
                        rad,
                        [0x0C, 0x12, 0x08],
                        0.45,
                    );
                    tree_crown(
                        img,
                        fx + px,
                        fy + py,
                        rad,
                        hash(px as i32, py as i32, 3),
                        false,
                    );
                }
            }
            (_, Town | City) => {
                let city = t == City;
                let n = if city { 14 } else { 6 };
                let angle = (hash(env.hex.col, env.hex.row, 9) % 6) as f32 * 0.26 - 0.6;
                let pts = scatter_seeded(
                    env.hex,
                    21,
                    n,
                    if city { 0.62 } else { 0.5 },
                    r,
                    if city { 0.2 } else { 0.26 },
                );
                if city {
                    // Paved streets and squares under the blocks.
                    for_hex_pixels(cx, cy, r * 0.78, |x, y, _, _| {
                        let n = fbm(x as f32 * 0.3, y as f32 * 0.3, 7, 2);
                        blend(img, x, y, shade([0x7A, 0x72, 0x66], 0.9 + n * 0.2), 0.85);
                    });
                }
                for (i, (px, py)) in pts.into_iter().enumerate() {
                    let jitter = (hash(i as i32, env.hex.col, 4) % 5) as f32 * 0.1 - 0.2;
                    let (w, hh) = if city {
                        (r * 0.12, r * 0.085)
                    } else {
                        (r * 0.11, r * 0.07)
                    };
                    if !city {
                        ellipse(
                            img,
                            fx + px,
                            fy + py,
                            w * 1.6,
                            hh * 1.8,
                            [0x6A, 0x82, 0x40],
                            0.6,
                        );
                    }
                    roof(
                        img,
                        fx + px,
                        fy + py,
                        w,
                        hh,
                        angle + jitter,
                        roof_colour(era, hash(i as i32, env.hex.row, 5)),
                    );
                }
                if city || env.variant == 2 {
                    // Church or temple: cross-shaped roof.
                    let (x, y) = (fx + r * 0.05, fy - r * 0.05);
                    roof(img, x, y, r * 0.14, r * 0.06, angle, [0x7A, 0x74, 0x6C]);
                    roof(img, x, y, r * 0.06, r * 0.12, angle, [0x7A, 0x74, 0x6C]);
                }
            }
            (_, Fort) => paint_fort(img, fx, fy, r, era, theme),
            (_, Airfield) => {
                let (w, h) = (r * 0.62, r * 0.1);
                let pts = [
                    (fx - w, fy - h),
                    (fx + w, fy - h),
                    (fx + w, fy + h),
                    (fx - w, fy + h),
                ];
                polygon(img, &pts, [0x4A, 0x4C, 0x4E], 1.0);
                let mut x = fx - w + r * 0.08;
                while x < fx + w - r * 0.1 {
                    rect(
                        img,
                        x as i32,
                        fy as i32,
                        (r * 0.06) as i32,
                        1,
                        [0xE8, 0xE8, 0xE4],
                        1.0,
                    );
                    x += r * 0.12;
                }
                for k in 0..4 {
                    rect(
                        img,
                        (fx - w + 2.0) as i32,
                        (fy - h + 2.0 + k as f32 * h * 0.45) as i32,
                        (r * 0.05) as i32,
                        1,
                        [0xE8, 0xE8, 0xE4],
                        1.0,
                    );
                }
                roof(
                    img,
                    fx - r * 0.25,
                    fy - r * 0.32,
                    r * 0.14,
                    r * 0.08,
                    0.0,
                    [0x7E, 0x84, 0x8A],
                );
            }
            (_, Mountain) | (_, Hill) if theme == CampaignTheme::Land => {
                if t == Hill && env.variant == 2 {
                    for (px, py) in scatter_seeded(env.hex, 31, 4, 0.55, r, 0.25) {
                        let rad = r * 0.07;
                        disc(
                            img,
                            fx + px + rad * 0.45,
                            fy + py + rad * 0.55,
                            rad,
                            [0x0C, 0x12, 0x08],
                            0.4,
                        );
                        tree_crown(
                            img,
                            fx + px,
                            fy + py,
                            rad,
                            hash(px as i32, py as i32, 5),
                            false,
                        );
                    }
                }
            }
            (_, Swamp) if theme == CampaignTheme::Land => {
                for (px, py) in scatter_seeded(env.hex, 41, 10, 0.7, r, 0.12) {
                    let (x, y) = (fx + px, fy + py);
                    for k in -1..=1 {
                        stroke(
                            img,
                            (x + k as f32 * 2.0, y + 2.0),
                            (x + k as f32 * 2.5, y - r * 0.05),
                            1.0,
                            [0x5A, 0x6A, 0x38],
                            0.9,
                        );
                    }
                }
            }
            _ => {}
        }

        // Woods and palm groves are drawn by every hex near them, so crowns that cross a hex edge
        // are whole and the edge of a wood follows the jittered owner map rather than the grid.
        let forest_near = t == Forest || env.nbs.contains(&Some(Forest));
        if forest_near && theme == CampaignTheme::Desert {
                for (u, v, _) in scatter(0.36, Forest, 0.4, 72) {
                    let (x, y) = to_px(u, v);
                    palm_top(img, x, y, r * 0.15);
                }
        } else if forest_near && theme == CampaignTheme::Land {
                let trees = scatter(0.15, Forest, 0.9, 73);
                for &(u, v, hh) in &trees {
                    let (x, y) = to_px(u, v);
                    let rad = r * (0.075 + (hh % 100) as f32 / 100.0 * 0.04);
                    disc(
                        img,
                        x + rad * 0.45,
                        y + rad * 0.55,
                        rad * 1.05,
                        [0x0C, 0x12, 0x08],
                        0.45,
                    );
                }
                for &(u, v, hh) in &trees {
                    let (x, y) = to_px(u, v);
                    let rad = r * (0.075 + (hh % 100) as f32 / 100.0 * 0.04);
                    tree_crown(img, x, y, rad, hh, era == ArtEra::Fantasy && hh % 7 == 0);
                }
        }
    }
}

/// Fortifications by era: stone curtain walls with towers, a bastioned earthwork, trenches and
/// concrete bunkers, or a metal installation.
fn paint_fort(img: &mut RgbaImage, fx: f32, fy: f32, r: f32, era: ArtEra, theme: CampaignTheme) {
    match era {
        ArtEra::Industrial => {
            // Zigzag trench lines with sandbag parapets, shell craters and two bunkers.
            for (k, oy) in [(0, -0.28f32), (1, 0.12)] {
                let mut pts = Vec::new();
                for i in 0..=8 {
                    let x = fx - r * 0.7 + i as f32 * r * 0.175;
                    let y = fy
                        + oy * r
                        + if i % 2 == 0 { -r * 0.07 } else { r * 0.07 }
                        + k as f32 * 2.0;
                    pts.push((x, y));
                }
                for w in pts.windows(2) {
                    stroke(
                        img,
                        (w[0].0, w[0].1 - r * 0.035),
                        (w[1].0, w[1].1 - r * 0.035),
                        r * 0.035,
                        [0xA8, 0x9C, 0x7A],
                        1.0,
                    );
                    stroke(img, w[0], w[1], r * 0.05, [0x3A, 0x2E, 0x22], 1.0);
                }
            }
            for k in 0..5 {
                let (x, y) = (
                    fx + (h01(k, 3, 9) - 0.5) * r * 1.2,
                    fy + (h01(k, 4, 9) - 0.5) * r * 1.0,
                );
                disc(img, x, y, r * 0.07, [0x8A, 0x7A, 0x5A], 0.8);
                disc(img, x + 1.0, y + 1.0, r * 0.05, [0x3A, 0x30, 0x24], 0.9);
            }
            for (x, y) in [(fx - r * 0.3, fy - r * 0.05), (fx + r * 0.3, fy + r * 0.35)] {
                ellipse(
                    img,
                    x + r * 0.05,
                    y + r * 0.06,
                    r * 0.13,
                    r * 0.09,
                    [0x0C, 0x0C, 0x0A],
                    0.45,
                );
                sphere(img, x, y, r * 0.11, [0x9A, 0x96, 0x8E], 0.15);
                rect(
                    img,
                    (x - r * 0.06) as i32,
                    (y + r * 0.02) as i32,
                    (r * 0.12) as i32,
                    2,
                    [0x1A, 0x1A, 0x18],
                    1.0,
                );
            }
        }
        ArtEra::Gunpowder => {
            // Star fort: ditch, grassy rampart with bastions, parade ground.
            let star = |scale: f32| -> Vec<(f32, f32)> {
                (0..10)
                    .map(|k| {
                        let a =
                            -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
                        let rr = if k % 2 == 0 { r * 0.62 } else { r * 0.4 } * scale;
                        (fx + a.cos() * rr, fy + a.sin() * rr * 0.9)
                    })
                    .collect()
            };
            polygon(img, &star(1.12), [0x4A, 0x5A, 0x6A], 0.8);
            polygon(img, &star(1.0), [0x7A, 0x8A, 0x4A], 1.0);
            let inner: Vec<(f32, f32)> =
                star(0.9).iter().map(|&(x, y)| (x + 1.0, y + 1.5)).collect();
            polygon(img, &inner, [0x5E, 0x6E, 0x3A], 1.0);
            polygon(img, &star(0.72), [0xA8, 0x9A, 0x7A], 1.0);
            roof(img, fx, fy, r * 0.13, r * 0.07, 0.0, [0x8E, 0x4A, 0x34]);
        }
        ArtEra::SciFi => {
            let hexagon: Vec<(f32, f32)> = (0..6).map(|i| vertex(fx, fy, r * 0.5, i)).collect();
            let shadow: Vec<(f32, f32)> = hexagon
                .iter()
                .map(|&(x, y)| (x + r * 0.06, y + r * 0.08))
                .collect();
            polygon(img, &shadow, [0x08, 0x08, 0x0A], 0.5);
            polygon(img, &hexagon, [0x8A, 0x92, 0x9C], 1.0);
            let inner: Vec<(f32, f32)> = (0..6).map(|i| vertex(fx, fy, r * 0.32, i)).collect();
            polygon(img, &inner, [0x5E, 0x66, 0x70], 1.0);
            sphere(img, fx, fy, r * 0.14, [0xC8, 0xD0, 0xDA], 0.6);
            let _ = theme;
        }
        _ => {
            // Stone curtain wall with round towers and a courtyard.
            let (w, h) = (r * 0.5, r * 0.4);
            let wall = [0x9A, 0x94, 0x88];
            rect(
                img,
                (fx - w + r * 0.06) as i32,
                (fy - h + r * 0.08) as i32,
                (w * 2.0) as i32,
                (h * 2.0) as i32,
                [0x0C, 0x0C, 0x0A],
                0.45,
            );
            rect(
                img,
                (fx - w) as i32,
                (fy - h) as i32,
                (w * 2.0) as i32,
                (h * 2.0) as i32,
                wall,
                1.0,
            );
            rect(
                img,
                (fx - w + r * 0.08) as i32,
                (fy - h + r * 0.08) as i32,
                (w * 2.0 - r * 0.16) as i32,
                (h * 2.0 - r * 0.16) as i32,
                [0x8A, 0x7E, 0x62],
                1.0,
            );
            rect(
                img,
                (fx - w) as i32,
                (fy - h) as i32,
                (w * 2.0) as i32,
                2,
                shade(wall, 1.2),
                1.0,
            );
            for (x, y) in [
                (fx - w, fy - h),
                (fx + w, fy - h),
                (fx - w, fy + h),
                (fx + w, fy + h),
            ] {
                disc(
                    img,
                    x + r * 0.04,
                    y + r * 0.05,
                    r * 0.11,
                    [0x0C, 0x0C, 0x0A],
                    0.45,
                );
                sphere(img, x, y, r * 0.1, wall, 0.1);
            }
            roof(img, fx, fy, r * 0.14, r * 0.1, 0.0, [0x6E, 0x6A, 0x66]);
        }
    }
}

impl Style for Realistic {
    fn table(&self) -> C {
        [0x16, 0x18, 0x1A]
    }

    fn base_of(&self, t: TerrainType, theme: CampaignTheme) -> C {
        ground(t, theme, ArtEra::Gunpowder, 0.0, 0.0)
    }

    fn paint_ground(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, env: &HexEnv) {
        self.paint_pixels(img, cx, cy, r, env, env.era);
        self.paint_objects(img, cx, cy, r, env, env.era);
    }

    fn paint_unknown(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32) {
        // Unsurveyed: dark, low-contrast "no imagery" ground.
        for_hex_pixels(cx, cy, r + 0.6, |x, y, _, _| {
            let n = h01(x >> 3, y >> 3, 5) * 0.6 + h01(x, y, 6) * 0.2;
            put(img, x, y, shade([0x22, 0x26, 0x2A], 0.8 + n * 0.35));
        });
    }

    fn fog(&self) -> (C, f32) {
        ([0x1C, 0x20, 0x24], 0.45)
    }

    fn grid(&self) -> (C, f32) {
        ([0x00, 0x00, 0x00], 0.16)
    }

    fn pencils(&self) -> Pencils {
        Pencils {
            blue: [0x6F, 0xA8, 0xDC],
            red: [0xD9, 0x61, 0x4C],
            brass: [0xD8, 0xB2, 0x4A],
            paper: [0xF2, 0xF0, 0xE8],
        }
    }

    fn draw_counter(
        &self,
        img: &mut RgbaImage,
        cx: i32,
        cy: i32,
        r: f32,
        unit: &Unit,
        game: &GameState,
        other_layer: bool,
    ) {
        units::draw_miniature(img, cx, cy, r, unit, game, other_layer);
    }

    fn draw_objective(
        &self,
        img: &mut RgbaImage,
        cx: i32,
        cy: i32,
        r: f32,
        owner: Option<Side>,
        victory: bool,
        deploy: bool,
    ) {
        let col = match owner {
            Some(Side::Player) => [0x3A, 0x6E, 0xA8],
            Some(Side::Enemy) => [0xB0, 0x40, 0x34],
            None => [0xE8, 0xE4, 0xD8],
        };
        let (px, base) = (cx as f32 - r * 0.5, cy as f32 - r * 0.38);
        stroke(
            img,
            (px + 2.0, base + 1.0),
            (px + r * 0.12, base + r * 0.04),
            2.0,
            [0x00, 0x00, 0x00],
            0.35,
        );
        stroke(
            img,
            (px, base),
            (px, base - r * 0.42),
            (r * 0.025).max(1.0),
            [0x5A, 0x48, 0x34],
            1.0,
        );
        // Cloth with a ripple: lit upper half, shaded fold.
        let top = base - r * 0.42;
        for k in 0..((r * 0.3) as i32) {
            let t = k as f32 / (r * 0.3);
            let wave = (t * 6.0).sin() * r * 0.015;
            let x = px + 1.0 + k as f32;
            let c = shade(col, 1.05 - 0.25 * ((t * 6.0).cos() * 0.5 + 0.5));
            rect(
                img,
                x as i32,
                (top + wave) as i32,
                1,
                (r * 0.18) as i32,
                c,
                1.0,
            );
        }
        if victory {
            let (sx, sy) = (px + r * 0.42, top + r * 0.09);
            sphere(img, sx, sy, r * 0.07, [0xD8, 0xB2, 0x4A], 0.8);
            star(img, (sx - 2.0) as i32, (sy - 2.0) as i32, 1);
        }
        if deploy {
            let (tx, ty) = (cx as f32 + r * 0.42, cy as f32 - r * 0.45);
            polygon(
                img,
                &[
                    (tx - r * 0.12 + 2.0, ty + r * 0.1 + 2.0),
                    (tx + 2.0, ty - r * 0.08 + 2.0),
                    (tx + r * 0.12 + 2.0, ty + r * 0.1 + 2.0),
                ],
                [0x00, 0x00, 0x00],
                0.35,
            );
            polygon(
                img,
                &[
                    (tx - r * 0.12, ty + r * 0.1),
                    (tx, ty - r * 0.08),
                    (tx, ty + r * 0.1),
                ],
                [0xC8, 0xB8, 0x8E],
                1.0,
            );
            polygon(
                img,
                &[
                    (tx, ty - r * 0.08),
                    (tx + r * 0.12, ty + r * 0.1),
                    (tx, ty + r * 0.1),
                ],
                [0x9A, 0x8A, 0x62],
                1.0,
            );
        }
    }
}
