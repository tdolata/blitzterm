//! Painted miniatures on round bases for the realistic set.
//!
//! Every model is rendered on a 3× supersampled layer, so edges are smooth, and finished with a
//! thin dark silhouette line, like the black-lining of a painted figure. Parts are shaded as solids
//! lit from the north-west: domes for heads, helmets and hulls, tapered cylinders for limbs, necks
//! and barrels, cushioned panels for coats, hulls and wings. Soldiers wear their faction's uniform
//! from the campaign data (`uniform` in `campaign.toml`) or the art era's defaults; units with a
//! `figure` get a realistic version of that well-known character or machine. Finished miniatures
//! are cached per unit type, side, readiness and size, so a frame only composites them.

use super::super::prim::*;
use crate::data::{ArtEra, CampaignTheme, FigureDef, SpriteKind, UniformDef, UnitClass, UnitType};
use crate::game::{GameState, Side, Unit};
use image::RgbaImage;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

type P = (f32, f32);

const SS: usize = 3;
// Light from the upper left, towards the viewer; H is the half-vector for highlights.
const LX: f32 = -0.551;
const LY: f32 = -0.651;
const LZ: f32 = 0.521;
const HX: f32 = -0.316;
const HY: f32 = -0.373;
const HZ: f32 = 0.873;

const SKIN: C = [0xC8, 0x96, 0x74];
const WOOD: C = [0x7A, 0x56, 0x34];
const DARKWOOD: C = [0x4E, 0x36, 0x22];
const STEEL: C = [0xB4, 0xBA, 0xC2];
const IRON: C = [0x4A, 0x4C, 0x50];
const BRONZE: C = [0xB0, 0x86, 0x44];
const LEATHER: C = [0x3A, 0x2C, 0x22];
const BLACK: C = [0x1E, 0x1E, 0x22];
const WHITE: C = [0xE8, 0xE6, 0xE0];
const GOLD: C = [0xD8, 0xB2, 0x4A];
const CANVAS: C = [0xCE, 0xC4, 0xA6];

fn lit(c: C, nx: f32, ny: f32, nz: f32, spec: f32) -> C {
    let d = (nx * LX + ny * LY + nz * LZ).max(0.0);
    let mut o = shade(c, (0.4 + 0.62 * d / LZ).min(1.34));
    if spec > 0.0 {
        let s = (nx * HX + ny * HY + nz * HZ).max(0.0).powf(22.0) * spec;
        o = mix(o, [0xFF, 0xFC, 0xF0], s.min(1.0));
    }
    o
}

fn lerp(a: P, b: P, t: f32) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

fn hexc(v: &Option<String>) -> Option<C> {
    v.as_deref()
        .and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok())
        .map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

// ------------------------------------------------------------------ supersampled layer

struct Canvas {
    x0: f32,
    y0: f32,
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(x0: f32, y0: f32, wpx: usize, hpx: usize) -> Canvas {
        Canvas { x0, y0, w: wpx * SS, h: hpx * SS, px: vec![[0.0; 4]; wpx * SS * hpx * SS] }
    }

    /// Paints every sample inside `b` (x0, y0, x1, y1) for which `f` returns a colour and opacity.
    fn fill(&mut self, b: (f32, f32, f32, f32), mut f: impl FnMut(f32, f32) -> Option<(C, f32)>) {
        let s = SS as f32;
        let ix0 = ((b.0 - self.x0) * s).floor().max(0.0) as usize;
        let iy0 = ((b.1 - self.y0) * s).floor().max(0.0) as usize;
        let ix1 = (((b.2 - self.x0) * s).ceil().max(0.0) as usize).min(self.w);
        let iy1 = (((b.3 - self.y0) * s).ceil().max(0.0) as usize).min(self.h);
        for iy in iy0..iy1 {
            let y = self.y0 + (iy as f32 + 0.5) / s;
            for ix in ix0..ix1 {
                let x = self.x0 + (ix as f32 + 0.5) / s;
                if let Some((c, a)) = f(x, y) {
                    let a = a.clamp(0.0, 1.0);
                    let p = &mut self.px[iy * self.w + ix];
                    for i in 0..3 {
                        p[i] = c[i] as f32 / 255.0 * a + p[i] * (1.0 - a);
                    }
                    p[3] = a + p[3] * (1.0 - a);
                }
            }
        }
    }

    /// Darkens the outermost samples of the shapes above `from_y`: a thin silhouette line.
    fn outline(&mut self, from_y: f32, strength: f32) {
        let alpha: Vec<f32> = self.px.iter().map(|p| p[3]).collect();
        let di = 2isize;
        let y_end = (((from_y - self.y0) * SS as f32).max(0.0) as usize).min(self.h);
        let (w, h) = (self.w as isize, self.h as isize);
        let empty = |jx: isize, jy: isize| -> bool {
            if jx < 0 || jy < 0 || jx >= w || jy >= h {
                return true;
            }
            alpha[(jy * w + jx) as usize] < 0.3
        };
        for iy in 0..y_end as isize {
            for ix in 0..w {
                let i = (iy * w + ix) as usize;
                if alpha[i] < 0.5 {
                    continue;
                }
                if empty(ix - di, iy) || empty(ix + di, iy) || empty(ix, iy - di) || empty(ix, iy + di) {
                    for c in self.px[i].iter_mut().take(3) {
                        *c *= 1.0 - strength;
                    }
                }
            }
        }
    }

    /// Box-filters the samples into a pixel sprite; `grey_above` desaturates and dims everything
    /// above that line (a spent unit's model, not its base).
    fn into_sprite(self, grey_above: Option<f32>) -> Sprite {
        let (w, h) = (self.w / SS, self.h / SS);
        let mut px = vec![[0.0f32; 4]; w * h];
        let n = (SS * SS) as f32;
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for sy in 0..SS {
                    for sx in 0..SS {
                        let p = self.px[(y * SS + sy) * self.w + x * SS + sx];
                        for i in 0..4 {
                            acc[i] += p[i];
                        }
                    }
                }
                for v in acc.iter_mut() {
                    *v /= n;
                }
                if let Some(gy) = grey_above {
                    if (self.y0 + y as f32) < gy {
                        let l = (acc[0] + acc[1] + acc[2]) / 3.0;
                        for v in acc.iter_mut().take(3) {
                            *v = *v * 0.25 + l * 0.6;
                        }
                    }
                }
                px[y * w + x] = acc;
            }
        }
        Sprite { x0: self.x0 as i32, y0: self.y0 as i32, w, h, px }
    }
}

struct Sprite {
    x0: i32,
    y0: i32,
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Sprite {
    fn blit(&self, img: &mut RgbaImage, cx: i32, cy: i32) {
        let (iw, ih) = (img.width() as i32, img.height() as i32);
        for y in 0..self.h {
            let py = cy + self.y0 + y as i32;
            if py < 0 || py >= ih {
                continue;
            }
            for x in 0..self.w {
                let s = self.px[y * self.w + x];
                if s[3] < 0.003 {
                    continue;
                }
                let px = cx + self.x0 + x as i32;
                if px < 0 || px >= iw {
                    continue;
                }
                let q = img.get_pixel_mut(px as u32, py as u32);
                for i in 0..3 {
                    q[i] = (s[i] * 255.0 + q[i] as f32 * (1.0 - s[3])).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

// ------------------------------------------------------------------ shaded shapes

/// Dome-shaded ellipse.
fn ell(cv: &mut Canvas, cx: f32, cy: f32, rx: f32, ry: f32, c: C, spec: f32) {
    let (rx, ry) = (rx.max(0.3), ry.max(0.3));
    cv.fill((cx - rx, cy - ry, cx + rx, cy + ry), |x, y| {
        let (dx, dy) = ((x - cx) / rx, (y - cy) / ry);
        let d2 = dx * dx + dy * dy;
        (d2 <= 1.0).then(|| (lit(c, dx, dy, (1.0 - d2).sqrt(), spec), 1.0))
    });
}

/// Flat ellipse.
fn ellf(cv: &mut Canvas, cx: f32, cy: f32, rx: f32, ry: f32, c: C, a: f32) {
    let (rx, ry) = (rx.max(0.3), ry.max(0.3));
    cv.fill((cx - rx, cy - ry, cx + rx, cy + ry), |x, y| {
        let (dx, dy) = ((x - cx) / rx, (y - cy) / ry);
        (dx * dx + dy * dy <= 1.0).then_some((c, a))
    });
}

/// Tapered capsule from a (radius ra) to b (radius rb), shaded as a round solid.
fn limb(cv: &mut Canvas, a: P, b: P, ra: f32, rb: f32, c: C, spec: f32) {
    let (ra, rb) = (ra.max(0.35), rb.max(0.35));
    let m = ra.max(rb);
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let l2 = (vx * vx + vy * vy).max(1e-6);
    cv.fill((a.0.min(b.0) - m, a.1.min(b.1) - m, a.0.max(b.0) + m, a.1.max(b.1) + m), |x, y| {
        let t = (((x - a.0) * vx + (y - a.1) * vy) / l2).clamp(0.0, 1.0);
        let (qx, qy) = (a.0 + vx * t, a.1 + vy * t);
        let r = ra + (rb - ra) * t;
        let (dx, dy) = ((x - qx) / r, (y - qy) / r);
        let d2 = dx * dx + dy * dy;
        (d2 <= 1.0).then(|| (lit(c, dx, dy, (1.0 - d2).sqrt(), spec), 1.0))
    });
}

fn rod(cv: &mut Canvas, a: P, b: P, w: f32, c: C) {
    limb(cv, a, b, w / 2.0, w / 2.0, c, 0.25);
}

/// Inside test plus distance to, and outward normal of, the nearest edge.
fn poly_hit(pts: &[P], x: f32, y: f32) -> Option<(f32, f32, f32)> {
    let n = pts.len();
    let mut inside = false;
    let mut best = (f32::MAX, 0.0, 0.0);
    for i in 0..n {
        let (a, b) = (pts[(i + n - 1) % n], pts[i]);
        if (b.1 > y) != (a.1 > y) && x < (a.0 - b.0) * (y - b.1) / (a.1 - b.1) + b.0 {
            inside = !inside;
        }
        let (vx, vy) = (b.0 - a.0, b.1 - a.1);
        let l2 = (vx * vx + vy * vy).max(1e-6);
        let t = (((x - a.0) * vx + (y - a.1) * vy) / l2).clamp(0.0, 1.0);
        let (qx, qy) = (a.0 + vx * t, a.1 + vy * t);
        let d = ((qx - x).powi(2) + (qy - y).powi(2)).sqrt();
        if d < best.0 {
            let k = d.max(1e-4);
            best = (d, (qx - x) / k, (qy - y) / k);
        }
    }
    inside.then_some(best)
}

fn bbox(pts: &[P]) -> (f32, f32, f32, f32) {
    let x0 = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min);
    let y0 = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let x1 = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max);
    let y1 = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    (x0, y0, x1, y1)
}

/// Cushioned panel: flat in the middle, rounding off within `round` pixels of its outline.
fn poly(cv: &mut Canvas, pts: &[P], c: C, round: f32, spec: f32) {
    if pts.len() < 3 {
        return;
    }
    let round = round.max(0.5);
    cv.fill(bbox(pts), |x, y| {
        poly_hit(pts, x, y).map(|(d, nx, ny)| {
            let k = (1.0 - d / round).max(0.0);
            let k = k * k * 0.9;
            (lit(c, nx * k, ny * k, (1.0 - k * k).sqrt(), spec), 1.0)
        })
    });
}

/// Cushioned panel with a per-sample texture factor `tex(x, y)` multiplying the colour.
fn poly_tex(cv: &mut Canvas, pts: &[P], c: C, round: f32, tex: impl Fn(f32, f32) -> f32) {
    if pts.len() < 3 {
        return;
    }
    let round = round.max(0.5);
    cv.fill(bbox(pts), |x, y| {
        poly_hit(pts, x, y).map(|(d, nx, ny)| {
            let k = (1.0 - d / round).max(0.0);
            let k = k * k * 0.9;
            (lit(shade(c, tex(x, y)), nx * k, ny * k, (1.0 - k * k).sqrt(), 0.0), 1.0)
        })
    });
}

/// Outline of an ellipse as a polygon (for textured, cushioned masses).
fn ell_pts(c: P, rx: f32, ry: f32) -> Vec<P> {
    (0..28).map(|i| {
        let a = i as f32 * std::f32::consts::TAU / 28.0;
        (c.0 + a.cos() * rx, c.1 + a.sin() * ry)
    }).collect()
}

fn polyf(cv: &mut Canvas, pts: &[P], c: C, a: f32) {
    if pts.len() < 3 {
        return;
    }
    cv.fill(bbox(pts), |x, y| poly_hit(pts, x, y).map(|_| (c, a)));
}

/// Glowing energy blade or beam.
fn glow(cv: &mut Canvas, a: P, b: P, w: f32, c: C) {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let l2 = (vx * vx + vy * vy).max(1e-6);
    let m = w * 2.2;
    cv.fill((a.0.min(b.0) - m, a.1.min(b.1) - m, a.0.max(b.0) + m, a.1.max(b.1) + m), |x, y| {
        let t = (((x - a.0) * vx + (y - a.1) * vy) / l2).clamp(0.0, 1.0);
        let d = ((x - a.0 - vx * t).powi(2) + (y - a.1 - vy * t).powi(2)).sqrt();
        if d <= w * 0.45 {
            Some((mix(c, WHITE, 0.85), 1.0))
        } else if d <= m {
            Some((c, (1.0 - (d - w * 0.45) / (m - w * 0.45)).powf(1.6) * 0.9))
        } else {
            None
        }
    });
}

/// Spoked wheel seen from the side (slightly foreshortened).
fn wheel(cv: &mut Canvas, x: f32, y: f32, rr: f32, rim: C, wood: C, spokes: usize) {
    let rx = rr * 0.92;
    ell(cv, x, y, rx, rr, rim, 0.3);
    ellf(cv, x, y, rx * 0.82, rr * 0.82, shade(wood, 0.45), 1.0);
    for k in 0..spokes {
        let a = k as f32 * std::f32::consts::TAU / spokes as f32 + 0.2;
        rod(cv, (x, y), (x + a.cos() * rx * 0.8, y + a.sin() * rr * 0.8), (rr * 0.12).max(0.6), wood);
    }
    ell(cv, x, y, rr * 0.2, rr * 0.2, shade(rim, 1.1), 0.5);
}

// ------------------------------------------------------------------ soldiers

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hat {
    Bare,
    Shako,
    Bearskin,
    Bicorne,
    Kepi,
    Cap,
    Slouch,
    SteelBrim,
    SteelFlared,
    SteelCrested,
    Spiked,
    Wrapped,
    Crested,
    Pot,
    Conical,
    Dome,
    Hood,
    Wizard,
    Winged,
    Czapka,
    Cuirassier,
    SciHelm,
    TVisor,
    Lenses,
    Masked,
}

impl Hat {
    fn parse(s: &str) -> Option<Hat> {
        Some(match s {
            "shako" => Hat::Shako,
            "bearskin" => Hat::Bearskin,
            "bicorne" => Hat::Bicorne,
            "kepi" => Hat::Kepi,
            "cap" => Hat::Cap,
            "slouch_hat" => Hat::Slouch,
            "steel_brim" => Hat::SteelBrim,
            "steel_flared" => Hat::SteelFlared,
            "steel_crested" => Hat::SteelCrested,
            "spiked" => Hat::Spiked,
            "wrapped" => Hat::Wrapped,
            "crested" => Hat::Crested,
            "pot" => Hat::Pot,
            "bare" => Hat::Bare,
            "conical" => Hat::Conical,
            "hood" => Hat::Hood,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Coat {
    Jacket,
    Tails,
    Greatcoat,
    Tunic,
    Robe,
}

#[derive(Clone, Copy, PartialEq)]
enum Lower {
    Gaiters,
    Puttees,
    Boots,
    Bare,
    Trousers,
}

#[derive(Clone, Copy, PartialEq)]
enum Shield {
    None,
    Scutum,
    Oval,
    Round,
    Kite,
}

#[derive(Clone, Copy, PartialEq)]
enum Belts {
    None,
    Cross,
    Webbing,
    Leather,
}

#[derive(Clone, Copy, PartialEq)]
enum Arm {
    None,
    Musket,
    Rifle,
    Blaster,
    Spear,
    Pike,
    Sword,
    Sabre,
    Bow,
    Staff,
    Axe,
    Rammer,
    Lance,
    Shovel,
    Blade(C),
    Banner(C),
}

#[derive(Clone, Copy, PartialEq)]
enum Pose {
    Stand,
    Advance,
    Seated,
}

#[derive(Clone, Copy)]
struct Kit {
    coat: C,
    trousers: C,
    trim: C,
    skin: C,
    hair: C,
    boots: C,
    hat: Hat,
    hat_col: C,
    style: Coat,
    lower: Lower,
    belts: Belts,
    armour: Option<C>,
    shiny_armour: bool,
    shield: Shield,
    shield_col: C,
    arm: Arm,
    cloak: Option<C>,
    beard: Option<(C, f32)>,
    long_hair: bool,
    pack: Option<C>,
    void_face: bool,
    emblem: bool,
    plume: Option<C>,
}

impl Kit {
    fn new(coat: C, trousers: C) -> Kit {
        Kit {
            coat,
            trousers,
            trim: WHITE,
            skin: SKIN,
            hair: [0x4A, 0x36, 0x26],
            boots: BLACK,
            hat: Hat::Bare,
            hat_col: coat,
            style: Coat::Jacket,
            lower: Lower::Trousers,
            belts: Belts::None,
            armour: None,
            shiny_armour: false,
            shield: Shield::None,
            shield_col: coat,
            arm: Arm::None,
            cloak: None,
            beard: None,
            long_hair: false,
            pack: None,
            void_face: false,
            emblem: false,
            plume: None,
        }
    }
}

struct Grip {
    far: [P; 3],
    near: [P; 3],
    far_front: bool,
    weapon_behind: bool,
}

fn grip(arm: Arm, pose: Pose) -> Grip {
    let (sf, sn) = ((-0.06, 0.785), (0.07, 0.785));
    let hang_f = [sf, (-0.075, 0.645), (-0.07, 0.52)];
    let hang_n = [sn, (0.085, 0.645), (0.085, 0.52)];
    let reins = [sn, (0.13, 0.66), (0.22, 0.64)];
    let near_free = if pose == Pose::Seated { reins } else { hang_n };
    match arm {
        Arm::None => Grip { far: hang_f, near: near_free, far_front: false, weapon_behind: false },
        Arm::Musket => Grip { far: hang_f, near: [sn, (0.115, 0.665), (0.128, 0.56)], far_front: false, weapon_behind: false },
        Arm::Rifle | Arm::Blaster => Grip {
            far: [sf, (-0.03, 0.64), (0.02, 0.585)],
            near: [sn, (0.135, 0.665), (0.205, 0.725)],
            far_front: false,
            weapon_behind: false,
        },
        Arm::Spear | Arm::Pike | Arm::Axe | Arm::Lance | Arm::Banner(_) => Grip {
            far: [sf, (0.03, 0.665), (0.135, 0.68)],
            near: near_free,
            far_front: false,
            weapon_behind: true,
        },
        Arm::Sword => Grip { far: [sf, (0.03, 0.655), (0.13, 0.62)], near: near_free, far_front: false, weapon_behind: true },
        Arm::Sabre => Grip { far: [sf, (0.03, 0.64), (0.1, 0.62)], near: near_free, far_front: true, weapon_behind: false },
        Arm::Bow => Grip {
            far: [sf, (-0.03, 0.76), (0.05, 0.78)],
            near: [sn, (0.17, 0.78), (0.28, 0.79)],
            far_front: true,
            weapon_behind: false,
        },
        Arm::Staff => Grip { far: hang_f, near: [sn, (0.12, 0.68), (0.168, 0.66)], far_front: false, weapon_behind: false },
        Arm::Rammer => Grip {
            far: [sf, (0.0, 0.63), (0.06, 0.61)],
            near: [sn, (0.14, 0.7), (0.22, 0.765)],
            far_front: true,
            weapon_behind: false,
        },
        Arm::Shovel => Grip { far: hang_f, near: [sn, (0.12, 0.66), (0.1, 0.6)], far_front: false, weapon_behind: false },
        Arm::Blade(_) => Grip {
            far: [sf, (0.02, 0.64), (0.09, 0.605)],
            near: [sn, (0.1, 0.66), (0.112, 0.6)],
            far_front: true,
            weapon_behind: false,
        },
    }
}

/// Upper and lower arm with a hand.
fn arm(cv: &mut Canvas, pts: [P; 3], sleeve: C, skin: C, h: f32) {
    limb(cv, pts[0], pts[1], 0.043 * h, 0.036 * h, sleeve, 0.0);
    limb(cv, pts[1], pts[2], 0.037 * h, 0.03 * h, sleeve, 0.0);
    ell(cv, pts[2].0, pts[2].1, 0.028 * h, 0.03 * h, skin, 0.05);
}

fn leg(cv: &mut Canvas, hip: P, knee: P, ankle: P, k: &Kit, f: f32, h: f32) {
    let tr = shade(k.trousers, f);
    let lower = match k.lower {
        Lower::Gaiters | Lower::Boots => shade(k.boots, f),
        Lower::Puttees => shade(mix(k.trousers, [0x9A, 0x8C, 0x66], 0.25), f),
        Lower::Bare => shade(k.skin, f),
        Lower::Trousers => tr,
    };
    limb(cv, hip, knee, 0.062 * h, 0.046 * h, tr, 0.0);
    limb(cv, knee, ankle, 0.047 * h, 0.034 * h, lower, if k.lower == Lower::Boots { 0.3 } else { 0.0 });
    if k.lower == Lower::Puttees {
        for i in 1..4 {
            let t = i as f32 / 4.0;
            let p = lerp(knee, ankle, t);
            rod(cv, (p.0 - 0.035 * h, p.1 + 0.01 * h), (p.0 + 0.035 * h, p.1 - 0.012 * h), 0.006 * h, shade(lower, 0.75));
        }
    }
    let shoe = if k.lower == Lower::Bare { [0x6A, 0x4A, 0x2E] } else { shade(k.boots, f) };
    ell(cv, ankle.0 + 0.026 * h, ankle.1 + 0.014 * h, 0.05 * h, 0.022 * h, shoe, 0.2);
}

fn torso_pts(p: &impl Fn(f32, f32) -> P) -> Vec<P> {
    vec![
        p(-0.1, 0.795),
        p(-0.058, 0.825),
        p(0.062, 0.825),
        p(0.108, 0.795),
        p(0.118, 0.69),
        p(0.098, 0.56),
        p(0.104, 0.465),
        p(-0.098, 0.465),
        p(-0.094, 0.56),
        p(-0.116, 0.69),
    ]
}

/// A soldier, feet at (x, fy), height h, facing right in three-quarter view; a seated figure has
/// its hips at the saddle (fy - 0.49 h) and only its near leg showing.
fn person(cv: &mut Canvas, x: f32, fy: f32, h: f32, k: &Kit, pose: Pose) {
    let p = move |dx: f32, up: f32| (x + dx * h, fy - up * h);
    let mut g = grip(k.arm, pose);
    g.far = g.far.map(|q| p(q.0, q.1));
    g.near = g.near.map(|q| p(q.0, q.1));
    let far = |c: C| shade(c, 0.72);

    if let Some(c) = k.cloak {
        let bottom = if pose == Pose::Seated { 0.4 } else { 0.05 };
        poly(cv, &[p(-0.065, 0.815), p(0.045, 0.83), p(-0.01, bottom + 0.04), p(-0.21, bottom), p(-0.16, 0.48)], shade(c, 0.85), 0.06 * h, 0.0);
    }
    if let Some(c) = k.pack {
        poly(cv, &[p(-0.17, 0.77), p(-0.07, 0.785), p(-0.07, 0.59), p(-0.165, 0.6)], c, 0.04 * h, 0.0);
        limb(cv, p(-0.175, 0.79), p(-0.07, 0.8), 0.03 * h, 0.03 * h, shade(c, 0.85), 0.0);
    }
    if !g.far_front {
        arm(cv, g.far, far(k.coat), far(k.skin), h);
    }
    if g.weapon_behind {
        weapon(cv, k, &p, h, pose);
    }
    if k.style == Coat::Tails {
        poly(cv, &[p(-0.085, 0.52), p(-0.02, 0.52), p(-0.075, 0.3), p(-0.125, 0.31)], shade(k.coat, 0.8), 0.02 * h, 0.0);
        rod(cv, p(-0.1, 0.32), p(-0.08, 0.48), 0.014 * h, k.trim);
    }
    match pose {
        Pose::Seated => leg(cv, p(0.02, 0.49), p(0.18, 0.43), p(0.14, 0.2), k, 1.0, h),
        _ if k.style == Coat::Robe => {}
        Pose::Stand => {
            leg(cv, p(-0.04, 0.49), p(-0.045, 0.27), p(-0.055, 0.045), k, 0.78, h);
            leg(cv, p(0.04, 0.49), p(0.05, 0.27), p(0.055, 0.045), k, 1.0, h);
        }
        Pose::Advance => {
            leg(cv, p(-0.02, 0.49), p(-0.065, 0.275), p(-0.13, 0.06), k, 0.78, h);
            leg(cv, p(0.03, 0.49), p(0.115, 0.29), p(0.1, 0.045), k, 1.0, h);
        }
    }

    // Body.
    let skirt_to = match (k.style, pose) {
        (Coat::Robe, Pose::Seated) => Some((0.3, 0.13)),
        (Coat::Robe, _) => Some((0.005, 0.14)),
        (Coat::Greatcoat, Pose::Seated) => Some((0.36, 0.12)),
        (Coat::Greatcoat, _) => Some((0.24, 0.125)),
        (Coat::Tunic, _) => Some((0.34, 0.11)),
        _ => None,
    };
    if let Some((bot, wid)) = skirt_to {
        let fwd = if pose == Pose::Seated { 0.08 } else { 0.0 };
        poly(cv, &[p(-0.088, 0.52), p(0.09, 0.52), p(wid + fwd, bot), p(-wid + fwd * 0.5, bot - 0.01)], shade(k.coat, 0.95), 0.03 * h, 0.0);
        if k.style == Coat::Tunic {
            rod(cv, p(-wid + fwd * 0.5, bot + 0.005), p(wid + fwd, bot + 0.012), 0.016 * h, k.trim);
        }
        if k.style == Coat::Greatcoat {
            rod(cv, p(0.075, 0.5), p(wid + fwd - 0.02, bot + 0.01), 0.008 * h, shade(k.coat, 0.6));
        }
    }
    let torso = torso_pts(&p);
    poly(cv, &torso, k.coat, 0.045 * h, 0.0);
    if let Some(a) = k.armour {
        let ap = [p(-0.096, 0.79), p(-0.052, 0.815), p(0.056, 0.815), p(0.104, 0.79), p(0.114, 0.69), p(0.096, 0.56), p(0.1, 0.475), p(-0.094, 0.475), p(-0.09, 0.56), p(-0.112, 0.69)];
        if k.shiny_armour {
            poly(cv, &ap, a, 0.05 * h, 0.8);
        } else {
            // Mail: dull metal with a ring texture.
            poly_tex(cv, &ap, a, 0.045 * h, |sx, sy| 0.88 + h01((sx * 3.0) as i32, (sy * 3.0) as i32, 17) * 0.25);
        }
    }
    match k.belts {
        Belts::Cross => {
            rod(cv, p(-0.072, 0.795), p(0.08, 0.53), 0.022 * h, k.trim);
            rod(cv, p(0.07, 0.795), p(-0.07, 0.53), 0.022 * h, shade(k.trim, 0.92));
            let c = p(0.004, 0.655);
            ell(cv, c.0, c.1, 0.014 * h, 0.014 * h, GOLD, 0.6);
        }
        Belts::Webbing => {
            rod(cv, p(-0.086, 0.525), p(0.09, 0.525), 0.03 * h, k.trim);
            rod(cv, p(0.07, 0.8), p(-0.08, 0.53), 0.016 * h, k.trim);
            for dx in [0.02f32, 0.065] {
                poly(cv, &[p(dx, 0.585), p(dx + 0.035, 0.585), p(dx + 0.035, 0.535), p(dx, 0.535)], shade(k.trim, 1.1), 0.006 * h, 0.0);
            }
        }
        Belts::Leather => {
            rod(cv, p(-0.086, 0.525), p(0.09, 0.525), 0.026 * h, k.trim);
            rod(cv, p(0.07, 0.8), p(-0.08, 0.53), 0.014 * h, k.trim);
            let c = p(0.07, 0.525);
            ell(cv, c.0, c.1, 0.014 * h, 0.012 * h, BRONZE, 0.6);
        }
        Belts::None => {
            let c = if k.style == Coat::Robe { shade(k.trim, 0.9) } else { shade(k.coat, 0.55) };
            rod(cv, p(-0.086, 0.525), p(0.09, 0.525), 0.018 * h, c);
        }
    }
    if k.emblem {
        // A white tree on a black surcoat.
        let c = [0xE4, 0xE6, 0xEA];
        rod(cv, p(0.025, 0.57), p(0.025, 0.73), 0.012 * h, c);
        for (dx, up) in [(-0.025f32, 0.72), (0.075, 0.72), (-0.01, 0.76), (0.06, 0.76), (0.025, 0.78)] {
            rod(cv, p(0.025, 0.68), p(dx, up), 0.008 * h, c);
        }
    }
    if g.far_front {
        arm(cv, g.far, far(k.coat), far(k.skin), h);
    }
    if !g.weapon_behind {
        weapon(cv, k, &p, h, pose);
    }
    arm(cv, g.near, k.coat, k.skin, h);
    if let Arm::Blade(_) = k.arm {
        let hp = g.near[2];
        ell(cv, hp.0, hp.1, 0.025 * h, 0.027 * h, k.skin, 0.05);
    }
    shield(cv, k, &p, h, pose);
    head(cv, k, &p, h);
}

fn weapon(cv: &mut Canvas, k: &Kit, p: &impl Fn(f32, f32) -> P, h: f32, pose: Pose) {
    let seated = pose == Pose::Seated;
    match k.arm {
        Arm::Musket => {
            limb(cv, p(0.132, 0.43), p(0.13, 0.62), 0.03 * h, 0.019 * h, WOOD, 0.2);
            rod(cv, p(0.13, 0.62), p(0.128, 1.1), 0.017 * h, IRON);
            rod(cv, p(0.126, 1.1), p(0.124, 1.27), 0.009 * h, STEEL);
        }
        Arm::Rifle => {
            limb(cv, p(-0.05, 0.55), p(0.095, 0.655), 0.03 * h, 0.019 * h, WOOD, 0.2);
            limb(cv, p(0.095, 0.655), p(0.3, 0.835), 0.016 * h, 0.012 * h, WOOD, 0.2);
            rod(cv, p(0.29, 0.825), p(0.335, 0.865), 0.011 * h, IRON);
            rod(cv, p(0.335, 0.865), p(0.42, 0.94), 0.008 * h, STEEL);
        }
        Arm::Blaster => {
            limb(cv, p(-0.02, 0.58), p(0.09, 0.665), 0.026 * h, 0.022 * h, BLACK, 0.4);
            limb(cv, p(0.09, 0.665), p(0.26, 0.8), 0.02 * h, 0.016 * h, [0x2A, 0x2C, 0x30], 0.5);
            rod(cv, p(0.07, 0.71), p(0.16, 0.775), 0.012 * h, [0x3A, 0x3C, 0x42]);
        }
        Arm::Spear | Arm::Pike | Arm::Lance => {
            let top = match k.arm {
                Arm::Pike => 1.75,
                Arm::Lance => 1.58,
                _ => 1.4,
            };
            let foot = if seated { 0.15 } else { 0.0 };
            let (b, t) = (p(0.145, foot), p(0.125, top));
            rod(cv, b, t, 0.02 * h, WOOD);
            let tip = p(0.123, top + 0.12);
            poly(cv, &[(t.0 - 0.022 * h, t.1), tip, (t.0 + 0.022 * h, t.1), (t.0, t.1 + 0.03 * h)], STEEL, 0.01 * h, 0.7);
            if k.arm == Arm::Lance {
                let a = p(0.125, top - 0.02);
                poly(cv, &[a, p(-0.1, top - 0.05), p(-0.04, top - 0.09), p(-0.1, top - 0.13), p(0.125, top - 0.14)], k.trim, 0.01 * h, 0.0);
                polyf(cv, &[a, p(-0.1, top - 0.05), p(-0.07, top - 0.07), p(0.125, top - 0.08)], k.coat, 1.0);
            }
        }
        Arm::Sword => {
            let hp = p(0.13, 0.62);
            rod(cv, (hp.0 - 0.03 * h, hp.1 + 0.02 * h), (hp.0 + 0.03 * h, hp.1 - 0.02 * h), 0.014 * h, BRONZE);
            limb(cv, hp, p(0.22, 0.98), 0.014 * h, 0.006 * h, STEEL, 0.8);
        }
        Arm::Sabre => {
            let hp = p(0.1, 0.62);
            limb(cv, hp, p(0.035, 1.08), 0.012 * h, 0.006 * h, STEEL, 0.8);
            ell(cv, hp.0, hp.1, 0.02 * h, 0.02 * h, BRONZE, 0.5);
        }
        Arm::Bow => {
            let (top, mid, bot) = (p(0.25, 1.08), p(0.305, 0.79), p(0.25, 0.5));
            let n = 10;
            let mut prev = top;
            for i in 1..=n {
                let t = i as f32 / n as f32;
                let a = lerp(lerp(top, mid, t), lerp(mid, bot, t), t);
                rod(cv, prev, a, 0.017 * h, DARKWOOD);
                prev = a;
            }
            rod(cv, top, p(0.05, 0.78), 0.004 * h, [0xD8, 0xD0, 0xB8]);
            rod(cv, p(0.05, 0.78), bot, 0.004 * h, [0xD8, 0xD0, 0xB8]);
        }
        Arm::Staff => {
            rod(cv, p(0.18, 0.0), p(0.162, 1.12), 0.024 * h, DARKWOOD);
            let k2 = p(0.16, 1.14);
            ell(cv, k2.0, k2.1, 0.03 * h, 0.035 * h, [0x8A, 0x6A, 0x44], 0.2);
        }
        Arm::Axe => {
            rod(cv, p(0.14, 0.45), p(0.15, 0.95), 0.022 * h, WOOD);
            poly(cv, &[p(0.15, 0.95), p(0.25, 0.99), p(0.26, 0.82), p(0.15, 0.86)], STEEL, 0.015 * h, 0.7);
        }
        Arm::Rammer => {
            rod(cv, p(-0.15, 0.45), p(0.46, 0.98), 0.018 * h, WOOD);
            limb(cv, p(0.44, 0.965), p(0.5, 1.01), 0.03 * h, 0.03 * h, [0x3A, 0x34, 0x2E], 0.0);
        }
        Arm::Shovel => {
            rod(cv, p(0.13, 0.56), p(-0.06, 1.02), 0.018 * h, WOOD);
            poly(cv, &[p(-0.05, 1.0), p(-0.1, 1.1), p(-0.14, 1.05), p(-0.09, 0.97)], IRON, 0.01 * h, 0.4);
        }
        Arm::Blade(c) => {
            rod(cv, p(0.085, 0.57), p(0.125, 0.645), 0.024 * h, [0x9A, 0x9C, 0xA2]);
            glow(cv, p(0.125, 0.645), p(0.25, 1.15), 0.03 * h, c);
        }
        Arm::Banner(c) => {
            let base = if seated { 0.2 } else { 0.0 };
            rod(cv, p(0.14, base), p(0.125, 1.62), 0.02 * h, DARKWOOD);
            let f = p(0.125, 1.64);
            ell(cv, f.0, f.1, 0.025 * h, 0.025 * h, GOLD, 0.7);
            // The cloth, hanging in folds from the staff.
            let (x0, x1, top, bot) = (p(0.125, 0.0).0, p(0.48, 0.0).0, p(0.0, 1.58).1, p(0.0, 1.22).1);
            cv.fill((x0, top - 0.03 * h, x1 + 0.03 * h, bot + 0.05 * h), |sx, sy| {
                let t = (sx - x0) / (x1 - x0);
                let wave = (t * 9.0).sin() * 0.025 * h * t;
                if !(0.0..=1.0).contains(&t) || sy < top + wave || sy > bot + wave {
                    return None;
                }
                let v = (sy - top - wave) / (bot - top);
                let c2 = if v > 0.36 && v < 0.64 { mix(c, WHITE, 0.75) } else { c };
                Some((lit(c2, (t * 9.0).cos() * 0.5, 0.0, 0.86, 0.0), 1.0))
            });
        }
        Arm::None => {}
    }
}

fn shield(cv: &mut Canvas, k: &Kit, p: &impl Fn(f32, f32) -> P, h: f32, pose: Pose) {
    let (cx, cy) = if pose == Pose::Seated { p(0.06, 0.66) } else { p(0.09, 0.6) };
    let c = k.shield_col;
    match k.shield {
        Shield::None => {}
        Shield::Scutum => {
            let (w, hh) = (0.1 * h, 0.22 * h);
            let pts = [(cx - w, cy - hh), (cx + w * 0.9, cy - hh * 1.02), (cx + w, cy + hh), (cx - w * 0.9, cy + hh * 1.02)];
            poly(cv, &pts, c, w * 0.9, 0.1);
            ell(cv, cx, cy, w * 0.3, w * 0.3, BRONZE, 0.8);
            rod(cv, (cx - w * 0.7, cy), (cx - w * 0.35, cy), 0.012 * h, GOLD);
            rod(cv, (cx + w * 0.35, cy), (cx + w * 0.7, cy), 0.012 * h, GOLD);
        }
        Shield::Oval => {
            ell(cv, cx, cy, 0.11 * h, 0.2 * h, c, 0.05);
            limb(cv, (cx, cy - 0.17 * h), (cx, cy + 0.17 * h), 0.016 * h, 0.016 * h, shade(c, 0.8), 0.1);
            ell(cv, cx, cy, 0.035 * h, 0.04 * h, BRONZE, 0.7);
        }
        Shield::Round => {
            ell(cv, cx, cy, 0.14 * h, 0.15 * h, c, 0.1);
            ellf(cv, cx, cy, 0.105 * h, 0.115 * h, shade(c, 1.12), 0.5);
            ell(cv, cx, cy, 0.035 * h, 0.035 * h, BRONZE, 0.7);
        }
        Shield::Kite => {
            let pts = [(cx - 0.1 * h, cy - 0.17 * h), (cx + 0.1 * h, cy - 0.17 * h), (cx + 0.09 * h, cy + 0.02 * h), (cx, cy + 0.24 * h), (cx - 0.09 * h, cy + 0.02 * h)];
            poly(cv, &pts, c, 0.08 * h, 0.1);
            if k.emblem {
                let wt = [0xE4, 0xE6, 0xEA];
                rod(cv, (cx, cy - 0.1 * h), (cx, cy + 0.1 * h), 0.012 * h, wt);
                rod(cv, (cx - 0.05 * h, cy - 0.05 * h), (cx, cy - 0.01 * h), 0.008 * h, wt);
                rod(cv, (cx + 0.05 * h, cy - 0.05 * h), (cx, cy - 0.01 * h), 0.008 * h, wt);
            } else {
                rod(cv, (cx - 0.08 * h, cy - 0.03 * h), (cx + 0.08 * h, cy - 0.03 * h), 0.02 * h, k.trim);
            }
        }
    }
}

fn head(cv: &mut Canvas, k: &Kit, p: &impl Fn(f32, f32) -> P, h: f32) {
    let skin = k.skin;
    let at = |dx: f32, up: f32| p(dx, up);
    if k.void_face {
        // Deep hood with nothing inside.
        let hood = [at(-0.075, 0.8), at(-0.08, 0.92), at(-0.03, 1.0), at(0.04, 0.99), at(0.085, 0.92), at(0.07, 0.8)];
        poly(cv, &hood, k.coat, 0.04 * h, 0.0);
        let f = at(0.035, 0.89);
        ellf(cv, f.0, f.1, 0.036 * h, 0.055 * h, [0x05, 0x05, 0x07], 1.0);
        return;
    }
    limb(cv, at(0.0, 0.8), at(0.008, 0.855), 0.032 * h, 0.032 * h, shade(skin, 0.85), 0.0);
    let covers = matches!(k.hat, Hat::TVisor | Hat::Lenses | Hat::Masked | Hat::SciHelm);
    if !covers {
        if k.long_hair {
            poly(cv, &[at(-0.055, 0.95), at(0.0, 0.94), at(-0.025, 0.79), at(-0.075, 0.79)], k.hair, 0.02 * h, 0.1);
        }
        let c = at(0.012, 0.902);
        ell(cv, c.0, c.1, 0.06 * h, 0.068 * h, skin, 0.05);
        let jaw = at(0.03, 0.872);
        ell(cv, jaw.0, jaw.1, 0.043 * h, 0.033 * h, skin, 0.0);
        let nose = at(0.064, 0.896);
        ell(cv, nose.0, nose.1, 0.012 * h, 0.013 * h, shade(skin, 1.05), 0.1);
        let ear = at(-0.012, 0.898);
        ell(cv, ear.0, ear.1, 0.012 * h, 0.017 * h, shade(skin, 0.9), 0.0);
        let eye = at(0.046, 0.907);
        ellf(cv, eye.0, eye.1, 0.008 * h, 0.007 * h, [0x2A, 0x20, 0x1C], 0.9);
        if matches!(k.hat, Hat::Bare | Hat::Cap | Hat::Kepi | Hat::Shako | Hat::Bicorne | Hat::Slouch | Hat::Czapka | Hat::Wizard) {
            let hp = at(-0.008, 0.932);
            ell(cv, hp.0, hp.1, 0.05 * h, 0.042 * h, k.hair, 0.15);
        }
        if let Some((c, len)) = k.beard {
            poly(cv, &[at(-0.005, 0.89), at(0.068, 0.88), at(0.05, 0.86 - len), at(0.01, 0.87 - len * 0.7)], c, 0.02 * h, 0.05);
            rod(cv, at(0.035, 0.873), at(0.07, 0.872), 0.014 * h, c);
        }
    }
    let hcol = k.hat_col;
    let e = |cv: &mut Canvas, dx: f32, up: f32, rx: f32, ry: f32, c: C, s: f32| {
        let q = p(dx, up);
        ell(cv, q.0, q.1, rx * h, ry * h, c, s);
    };
    match k.hat {
        Hat::Bare => {}
        Hat::Shako => {
            poly(cv, &[at(-0.05, 0.935), at(0.068, 0.93), at(0.073, 1.06), at(-0.057, 1.068)], hcol, 0.02 * h, 0.2);
            let t = at(0.008, 1.064);
            ellf(cv, t.0, t.1, 0.065 * h, 0.012 * h, shade(hcol, 0.7), 1.0);
            poly(cv, &[at(0.03, 0.938), at(0.1, 0.922), at(0.095, 0.91), at(0.04, 0.925)], BLACK, 0.006 * h, 0.6);
            e(cv, 0.045, 0.99, 0.016, 0.018, GOLD, 0.7);
            let plume = k.plume.unwrap_or([0xC0, 0x2A, 0x24]);
            limb(cv, at(0.012, 1.07), at(0.008, 1.13), 0.014 * h, 0.019 * h, plume, 0.1);
        }
        Hat::Bearskin => {
            let pts = [at(-0.06, 0.93), at(0.07, 0.925), at(0.08, 1.04), at(0.045, 1.13), at(-0.02, 1.15), at(-0.068, 1.06)];
            poly_tex(cv, &pts, [0x22, 0x1C, 0x1A], 0.04 * h, |sx, sy| 0.8 + h01((sx * 2.0) as i32, (sy * 3.0) as i32, 5) * 0.4);
            if let Some(pl) = k.plume {
                limb(cv, at(-0.05, 1.0), at(-0.045, 1.1), 0.012 * h, 0.016 * h, pl, 0.0);
            }
        }
        Hat::Bicorne => {
            poly(cv, &[at(-0.1, 0.955), at(0.1, 0.955), at(0.065, 1.02), at(0.0, 1.045), at(-0.065, 1.02)], BLACK, 0.02 * h, 0.2);
            e(cv, 0.0, 1.0, 0.016, 0.016, [0x3A, 0x5A, 0xC0], 0.2);
        }
        Hat::Kepi => {
            poly(cv, &[at(-0.05, 0.94), at(0.06, 0.935), at(0.078, 1.005), at(-0.035, 1.025)], hcol, 0.018 * h, 0.1);
            poly(cv, &[at(0.03, 0.94), at(0.095, 0.927), at(0.09, 0.917), at(0.035, 0.93)], BLACK, 0.006 * h, 0.5);
        }
        Hat::Cap => {
            e(cv, 0.008, 0.975, 0.07, 0.026, hcol, 0.05);
            rod(cv, at(-0.05, 0.953), at(0.062, 0.953), 0.022 * h, shade(hcol, 0.7));
            poly(cv, &[at(0.03, 0.948), at(0.1, 0.935), at(0.095, 0.926), at(0.035, 0.938)], BLACK, 0.006 * h, 0.5);
        }
        Hat::Slouch => {
            e(cv, 0.0, 0.958, 0.105, 0.024, hcol, 0.05);
            e(cv, 0.0, 0.99, 0.056, 0.042, shade(hcol, 1.05), 0.05);
            rod(cv, at(-0.05, 0.968), at(0.055, 0.968), 0.012 * h, shade(hcol, 0.6));
        }
        Hat::SteelBrim => {
            e(cv, 0.006, 0.952, 0.1, 0.022, shade(hcol, 0.9), 0.25);
            e(cv, 0.006, 0.97, 0.06, 0.042, hcol, 0.3);
        }
        Hat::SteelFlared => {
            poly(cv, &[at(-0.055, 0.94), at(-0.03, 0.95), at(-0.035, 0.88), at(-0.088, 0.87)], shade(hcol, 0.85), 0.012 * h, 0.2);
            e(cv, 0.008, 0.945, 0.066, 0.06, hcol, 0.3);
            rod(cv, at(0.03, 0.912), at(0.082, 0.905), 0.012 * h, shade(hcol, 0.8));
        }
        Hat::SteelCrested => {
            e(cv, 0.0, 0.94, 0.085, 0.017, shade(hcol, 0.85), 0.2);
            e(cv, 0.008, 0.962, 0.058, 0.046, hcol, 0.3);
            limb(cv, at(-0.04, 0.996), at(0.045, 1.0), 0.008 * h, 0.006 * h, shade(hcol, 1.1), 0.4);
        }
        Hat::Spiked => {
            e(cv, 0.008, 0.955, 0.06, 0.05, BLACK, 0.5);
            limb(cv, at(0.008, 0.998), at(0.008, 1.07), 0.013 * h, 0.003 * h, GOLD, 0.6);
            rod(cv, at(0.03, 0.925), at(0.09, 0.915), 0.01 * h, BLACK);
        }
        Hat::Wrapped => {
            let (cx, cy) = at(0.008, 0.968);
            let (rx, ry) = (0.068 * h, 0.05 * h);
            cv.fill((cx - rx, cy - ry, cx + rx, cy + ry), |sx, sy| {
                let (dx, dy) = ((sx - cx) / rx, (sy - cy) / ry);
                let d2 = dx * dx + dy * dy;
                (d2 <= 1.0).then(|| {
                    let fold = ((dx * 2.0 + dy * 5.0) * 3.0).sin() * 0.1;
                    (lit(shade(hcol, 1.0 + fold), dx, dy, (1.0 - d2).sqrt(), 0.0), 1.0)
                })
            });
        }
        Hat::Crested | Hat::Pot => {
            poly(cv, &[at(0.03, 0.93), at(0.07, 0.915), at(0.06, 0.86), at(0.035, 0.87)], hcol, 0.01 * h, 0.4);
            e(cv, 0.006, 0.95, 0.062, 0.056, hcol, 0.6);
            rod(cv, at(-0.06, 0.92), at(0.06, 0.915), 0.012 * h, shade(hcol, 0.8));
            if k.hat == Hat::Crested {
                let plume = k.plume.unwrap_or([0xE0, 0xDA, 0xC8]);
                let arc = [at(0.05, 0.99), at(0.01, 1.07), at(-0.05, 1.07), at(-0.095, 1.0), at(-0.07, 0.99), at(-0.04, 1.03), at(0.0, 1.03)];
                poly(cv, &arc, plume, 0.015 * h, 0.0);
            } else {
                let plume = k.plume.unwrap_or([0x8A, 0x22, 0x1E]);
                e(cv, 0.006, 1.008, 0.012, 0.012, hcol, 0.6);
                limb(cv, at(0.0, 1.01), at(-0.08, 0.94), 0.02 * h, 0.012 * h, plume, 0.0);
            }
        }
        Hat::Conical | Hat::Dome => {
            e(cv, 0.006, 0.948, 0.062, 0.05, hcol, 0.6);
            if k.hat == Hat::Conical {
                poly(cv, &[at(-0.055, 0.96), at(0.065, 0.96), at(0.008, 1.06)], hcol, 0.02 * h, 0.6);
            }
            rod(cv, at(0.056, 0.93), at(0.06, 0.875), 0.012 * h, shade(hcol, 0.9));
        }
        Hat::Hood => {
            let hood = [at(-0.072, 0.81), at(-0.078, 0.93), at(-0.03, 0.995), at(0.04, 0.99), at(0.078, 0.93), at(0.05, 0.86)];
            poly(cv, &hood, hcol, 0.035 * h, 0.0);
            e(cv, 0.035, 0.895, 0.034, 0.048, skin, 0.0);
            if let Some((c, len)) = k.beard {
                poly(cv, &[at(0.0, 0.885), at(0.065, 0.88), at(0.05, 0.86 - len), at(0.015, 0.87 - len * 0.7)], c, 0.02 * h, 0.05);
            }
            let eye = at(0.05, 0.905);
            ellf(cv, eye.0, eye.1, 0.007 * h, 0.006 * h, [0x2A, 0x20, 0x1C], 0.9);
        }
        Hat::Wizard => {
            e(cv, 0.0, 0.955, 0.115, 0.028, shade(hcol, 0.85), 0.0);
            poly(cv, &[at(-0.055, 0.958), at(0.062, 0.958), at(0.025, 1.08), at(-0.04, 1.22), at(-0.02, 1.08)], hcol, 0.02 * h, 0.0);
        }
        Hat::Winged => {
            let silver = [0xD0, 0xD4, 0xDA];
            poly(cv, &[at(-0.03, 0.95), at(-0.15, 1.07), at(-0.13, 1.02), at(-0.155, 1.01), at(-0.12, 0.98), at(-0.14, 0.96)], [0xF0, 0xF0, 0xEC], 0.01 * h, 0.0);
            poly(cv, &[at(-0.062, 0.87), at(0.066, 0.87), at(0.064, 0.98), at(0.0, 1.06), at(-0.064, 0.98)], silver, 0.03 * h, 0.8);
            rod(cv, at(0.04, 0.9), at(0.075, 0.9), 0.02 * h, [0x2A, 0x2C, 0x32]);
        }
        Hat::Czapka => {
            poly(cv, &[at(-0.045, 0.94), at(0.06, 0.935), at(0.045, 1.02), at(-0.03, 1.02)], hcol, 0.015 * h, 0.1);
            poly(cv, &[at(-0.07, 1.02), at(0.075, 1.015), at(0.09, 1.07), at(-0.06, 1.08)], k.trim, 0.012 * h, 0.1);
            poly(cv, &[at(0.03, 0.94), at(0.1, 0.927), at(0.095, 0.917), at(0.035, 0.93)], BLACK, 0.006 * h, 0.5);
        }
        Hat::Cuirassier => {
            limb(cv, at(-0.03, 1.0), at(-0.11, 0.84), 0.02 * h, 0.03 * h, BLACK, 0.0);
            e(cv, 0.006, 0.955, 0.062, 0.055, STEEL, 0.8);
            limb(cv, at(0.05, 0.99), at(-0.04, 1.03), 0.016 * h, 0.016 * h, GOLD, 0.6);
            if let Some(pl) = k.plume {
                limb(cv, at(-0.03, 1.0), at(-0.02, 1.1), 0.01 * h, 0.014 * h, pl, 0.0);
            }
        }
        Hat::SciHelm | Hat::TVisor | Hat::Lenses => {
            e(cv, 0.012, 0.905, 0.064, 0.072, hcol, 0.7);
            match k.hat {
                Hat::TVisor => {
                    poly(cv, &[at(0.02, 0.925), at(0.08, 0.92), at(0.078, 0.905), at(0.02, 0.91)], BLACK, 0.004 * h, 0.4);
                    poly(cv, &[at(0.052, 0.91), at(0.07, 0.91), at(0.068, 0.86), at(0.055, 0.86)], BLACK, 0.004 * h, 0.4);
                    rod(cv, at(-0.04, 0.965), at(0.05, 0.965), 0.014 * h, k.trim);
                }
                Hat::Lenses => {
                    let a = at(0.055, 0.912);
                    ellf(cv, a.0, a.1, 0.017 * h, 0.019 * h, BLACK, 1.0);
                    let b = at(0.03, 0.914);
                    ellf(cv, b.0, b.1, 0.013 * h, 0.017 * h, BLACK, 0.9);
                    rod(cv, at(0.035, 0.868), at(0.075, 0.866), 0.01 * h, [0x7A, 0x7C, 0x84]);
                    rod(cv, at(-0.055, 0.905), at(0.0, 0.905), 0.008 * h, [0x8A, 0x8E, 0x96]);
                }
                _ => {
                    poly(cv, &[at(0.02, 0.93), at(0.08, 0.925), at(0.078, 0.89), at(0.02, 0.895)], [0x2E, 0x4A, 0x6A], 0.008 * h, 0.9);
                }
            }
        }
        Hat::Masked => {
            poly(cv, &[at(-0.075, 0.95), at(0.075, 0.95), at(0.095, 0.84), at(-0.095, 0.84)], hcol, 0.03 * h, 0.9);
            e(cv, 0.006, 0.955, 0.068, 0.06, hcol, 0.9);
            let a = at(0.03, 0.918);
            ellf(cv, a.0, a.1, 0.014 * h, 0.012 * h, [0x4A, 0x4C, 0x58], 1.0);
            let b = at(0.062, 0.918);
            ellf(cv, b.0, b.1, 0.012 * h, 0.012 * h, [0x4A, 0x4C, 0x58], 1.0);
            polyf(cv, &[at(0.03, 0.885), at(0.075, 0.885), at(0.06, 0.85), at(0.04, 0.85)], [0x8A, 0x8C, 0x94], 1.0);
        }
    }
}

// ------------------------------------------------------------------ animals

fn horse_coat(seed: &str) -> C {
    let h = seed.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    [[0x6E, 0x40, 0x24], [0x8A, 0x50, 0x2A], [0x32, 0x2A, 0x26], [0x9E, 0x9A, 0x92], [0x5A, 0x38, 0x24]][(h % 5) as usize]
}

#[allow(clippy::too_many_arguments)]
fn quad_leg(cv: &mut Canvas, a: P, joint: P, b: P, r0: f32, r1: f32, r2: f32, c: C, hoof: C) {
    limb(cv, a, joint, r0, r1, c, 0.0);
    limb(cv, joint, b, r1, r2, c, 0.0);
    ell(cv, b.0 + r2 * 0.4, b.1 + r2 * 0.6, r2 * 1.35, r2 * 0.9, hoof, 0.2);
}

/// A horse in profile walking right; `hh` is the height at the withers. Returns the saddle point.
fn horse(cv: &mut Canvas, x: f32, fy: f32, hh: f32, coat: C, cloth: Option<(C, C)>) -> P {
    let q = move |dx: f32, up: f32| (x + dx * hh, fy - up * hh);
    let far = shade(coat, 0.66);
    let mane = if coat[0] > 0x90 { [0x6A, 0x66, 0x62] } else { shade(coat, 0.36) };
    let hoof = [0x2A, 0x26, 0x22];
    let e = |cv: &mut Canvas, dx: f32, up: f32, rx: f32, ry: f32, c: C| {
        let c0 = q(dx, up);
        ell(cv, c0.0, c0.1, rx * hh, ry * hh, c, 0.12);
    };
    // Tail and far legs.
    limb(cv, q(-0.58, 0.9), q(-0.7, 0.62), 0.055 * hh, 0.05 * hh, mane, 0.0);
    limb(cv, q(-0.7, 0.62), q(-0.66, 0.34), 0.05 * hh, 0.025 * hh, mane, 0.0);
    quad_leg(cv, q(0.3, 0.62), q(0.33, 0.34), q(0.38, 0.05), 0.075 * hh, 0.045 * hh, 0.036 * hh, far, hoof);
    limb(cv, q(-0.44, 0.72), q(-0.52, 0.38), 0.12 * hh, 0.05 * hh, far, 0.0);
    quad_leg(cv, q(-0.52, 0.38), q(-0.48, 0.2), q(-0.46, 0.05), 0.05 * hh, 0.038 * hh, 0.036 * hh, far, hoof);
    // Body: barrel, chest and quarters as rounded masses.
    e(cv, -0.04, 0.74, 0.44, 0.215, coat);
    e(cv, -0.38, 0.79, 0.23, 0.225, coat);
    e(cv, 0.3, 0.77, 0.2, 0.225, coat);
    // Neck, head, ears, mane.
    limb(cv, q(0.32, 0.84), q(0.55, 1.12), 0.15 * hh, 0.085 * hh, coat, 0.1);
    limb(cv, q(0.56, 1.15), q(0.78, 0.92), 0.085 * hh, 0.052 * hh, coat, 0.15);
    e(cv, 0.6, 1.1, 0.085, 0.08, coat);
    poly(cv, &[q(0.53, 1.2), q(0.55, 1.31), q(0.59, 1.21)], shade(coat, 0.85), 0.012 * hh, 0.0);
    limb(cv, q(0.27, 0.98), q(0.54, 1.24), 0.045 * hh, 0.035 * hh, mane, 0.0);
    limb(cv, q(0.56, 1.23), q(0.64, 1.15), 0.03 * hh, 0.015 * hh, mane, 0.0);
    let eye = q(0.63, 1.12);
    ellf(cv, eye.0, eye.1, 0.018 * hh, 0.015 * hh, [0x14, 0x10, 0x0E], 1.0);
    let nostril = q(0.78, 0.95);
    ellf(cv, nostril.0, nostril.1, 0.014 * hh, 0.012 * hh, [0x1A, 0x14, 0x12], 0.9);
    // Bridle.
    rod(cv, q(0.57, 1.18), q(0.74, 0.94), 0.014 * hh, LEATHER);
    rod(cv, q(0.66, 1.06), q(0.79, 1.0), 0.014 * hh, LEATHER);
    // Near legs: foreleg striding forward, hind leg pushing back.
    quad_leg(cv, q(0.38, 0.66), q(0.46, 0.36), q(0.52, 0.05), 0.09 * hh, 0.05 * hh, 0.04 * hh, coat, hoof);
    limb(cv, q(-0.32, 0.8), q(-0.38, 0.38), 0.15 * hh, 0.055 * hh, coat, 0.05);
    quad_leg(cv, q(-0.38, 0.38), q(-0.34, 0.2), q(-0.3, 0.05), 0.055 * hh, 0.04 * hh, 0.038 * hh, coat, hoof);
    if let Some((c, edge)) = cloth {
        poly(cv, &[q(-0.26, 0.96), q(0.12, 0.96), q(0.14, 0.62), q(-0.27, 0.6)], c, 0.04 * hh, 0.0);
        rod(cv, q(-0.27, 0.615), q(0.14, 0.635), 0.025 * hh, edge);
    }
    poly(cv, &[q(-0.18, 1.0), q(-0.12, 0.95), q(0.05, 0.95), q(0.11, 1.01), q(0.09, 0.9), q(-0.17, 0.9)], LEATHER, 0.025 * hh, 0.3);
    rod(cv, q(-0.02, 0.92), q(0.0, 0.56), 0.022 * hh, LEATHER);
    q(-0.04, 0.98)
}

/// A warg: a huge, shaggy wolf.
fn warg(cv: &mut Canvas, x: f32, fy: f32, hh: f32, coat: C) -> P {
    let q = move |dx: f32, up: f32| (x + dx * hh, fy - up * hh);
    let far = shade(coat, 0.65);
    let paw = [0x22, 0x20, 0x1E];
    let fur = move |sx: f32, sy: f32| 0.82 + h01((sx * 1.5) as i32, (sy * 4.0) as i32, 9) * 0.36;
    limb(cv, q(-0.5, 0.78), q(-0.75, 0.6), 0.08 * hh, 0.03 * hh, far, 0.0);
    quad_leg(cv, q(0.28, 0.58), q(0.3, 0.3), q(0.3, 0.04), 0.07 * hh, 0.045 * hh, 0.04 * hh, far, paw);
    quad_leg(cv, q(-0.42, 0.6), q(-0.5, 0.3), q(-0.45, 0.04), 0.08 * hh, 0.045 * hh, 0.04 * hh, far, paw);
    poly_tex(cv, &ell_pts(q(-0.08, 0.72), 0.5 * hh, 0.2 * hh), coat, 0.16 * hh, fur);
    poly_tex(cv, &ell_pts(q(0.3, 0.8), 0.24 * hh, 0.25 * hh), coat, 0.16 * hh, fur);
    poly_tex(cv, &[q(0.36, 0.98), q(0.58, 1.02), q(0.84, 0.86), q(0.82, 0.77), q(0.58, 0.74), q(0.42, 0.72)], coat, 0.08 * hh, fur);
    poly(cv, &[q(0.5, 0.98), q(0.52, 1.12), q(0.6, 0.98)], shade(coat, 0.8), 0.01 * hh, 0.0);
    polyf(cv, &[q(0.62, 0.8), q(0.82, 0.8), q(0.7, 0.76)], [0x1A, 0x10, 0x10], 1.0);
    for i in 0..3 {
        rod(cv, q(0.66 + i as f32 * 0.05, 0.8), q(0.665 + i as f32 * 0.05, 0.765), 0.012 * hh, [0xE8, 0xE2, 0xD0]);
    }
    let eye = q(0.62, 0.9);
    ellf(cv, eye.0, eye.1, 0.02 * hh, 0.014 * hh, [0xE8, 0xC0, 0x30], 1.0);
    quad_leg(cv, q(0.36, 0.64), q(0.42, 0.3), q(0.44, 0.04), 0.1 * hh, 0.06 * hh, 0.05 * hh, coat, paw);
    quad_leg(cv, q(-0.32, 0.66), q(-0.4, 0.3), q(-0.32, 0.04), 0.12 * hh, 0.06 * hh, 0.05 * hh, coat, paw);
    q(-0.05, 0.9)
}

/// An elephant in profile; `eh` is the shoulder height. Returns the top of its back.
fn elephant(cv: &mut Canvas, x: f32, fy: f32, eh: f32, skin: C, tusks: usize) -> P {
    let q = move |dx: f32, up: f32| (x + dx * eh, fy - up * eh);
    let far = shade(skin, 0.68);
    let wr = move |sx: f32, sy: f32| 0.92 + h01((sx * 2.0) as i32, (sy * 0.7) as i32, 13) * 0.14;
    limb(cv, q(0.26, 0.6), q(0.27, 0.03), 0.1 * eh, 0.09 * eh, far, 0.0);
    limb(cv, q(-0.34, 0.6), q(-0.36, 0.03), 0.11 * eh, 0.09 * eh, far, 0.0);
    limb(cv, q(-0.52, 0.8), q(-0.6, 0.4), 0.02 * eh, 0.012 * eh, far, 0.0);
    poly_tex(cv, &ell_pts(q(-0.06, 0.72), 0.52 * eh, 0.33 * eh), skin, 0.3 * eh, wr);
    poly_tex(cv, &ell_pts(q(-0.34, 0.78), 0.26 * eh, 0.28 * eh), skin, 0.22 * eh, wr);
    // Head, ear, trunk, tusks.
    poly_tex(cv, &ell_pts(q(0.5, 0.86), 0.19 * eh, 0.22 * eh), skin, 0.15 * eh, wr);
    poly_tex(cv, &ell_pts(q(0.4, 0.8), 0.13 * eh, 0.2 * eh), shade(skin, 0.86), 0.08 * eh, wr);
    let trunk = [q(0.62, 0.78), q(0.7, 0.56), q(0.72, 0.34), q(0.69, 0.14), q(0.75, 0.08)];
    for (i, w) in trunk.windows(2).enumerate() {
        let r0 = (0.085 - i as f32 * 0.015) * eh;
        limb(cv, w[0], w[1], r0, r0 - 0.015 * eh, skin, 0.0);
    }
    for t in 0..tusks {
        let o = t as f32 * 0.08;
        let pts = [q(0.6 - o, 0.66), q(0.72 - o, 0.6), q(0.8 - o, 0.66), q(0.86 - o, 0.74)];
        for w in pts.windows(2) {
            rod(cv, w[0], w[1], 0.03 * eh, [0xEC, 0xE4, 0xCC]);
        }
    }
    let eye = q(0.56, 0.92);
    ellf(cv, eye.0, eye.1, 0.015 * eh, 0.012 * eh, [0x14, 0x10, 0x0E], 1.0);
    limb(cv, q(0.3, 0.6), q(0.33, 0.03), 0.12 * eh, 0.1 * eh, skin, 0.0);
    limb(cv, q(-0.3, 0.6), q(-0.28, 0.03), 0.13 * eh, 0.1 * eh, skin, 0.0);
    for xx in [0.33f32, -0.28] {
        let f = q(xx, 0.03);
        ellf(cv, f.0, f.1, 0.1 * eh, 0.025 * eh, shade(skin, 1.1), 0.8);
    }
    q(-0.08, 1.04)
}

// ------------------------------------------------------------------ machines

#[allow(clippy::too_many_arguments)]
fn gun_model(cv: &mut Canvas, x: f32, fy: f32, s: f32, era: ArtEra, heavy: bool, drab: C, anti_air: bool) {
    let q = move |dx: f32, up: f32| (x + dx * s, fy - up * s);
    match era {
        ArtEra::Gunpowder => {
            let barrel = if heavy { IRON } else { BRONZE };
            poly(cv, &[q(-0.62, 0.03), q(-0.55, 0.0), q(0.02, 0.2), q(0.0, 0.3)], WOOD, 0.03 * s, 0.0);
            let w = q(0.0, 0.2);
            wheel(cv, w.0, w.1, 0.2 * s, IRON, WOOD, 12);
            let (br, mz) = if heavy { (0.085, 0.06) } else { (0.07, 0.045) };
            limb(cv, q(-0.22, 0.3), q(0.48, 0.36), br * s, mz * s, barrel, 0.7);
            for t in [0.15f32, 0.55, 0.92] {
                let pnt = lerp(q(-0.22, 0.3), q(0.48, 0.36), t);
                let rr = (br + (mz - br) * t) * s * 1.15;
                limb(cv, (pnt.0, pnt.1 - rr), (pnt.0, pnt.1 + rr), 0.012 * s, 0.012 * s, shade(barrel, 1.1), 0.7);
            }
            let b = q(-0.24, 0.3);
            ell(cv, b.0, b.1, 0.03 * s, 0.03 * s, barrel, 0.6);
        }
        ArtEra::Industrial => {
            let c = mix(drab, [0x5A, 0x5E, 0x52], 0.4);
            if anti_air {
                poly(cv, &[q(-0.3, 0.0), q(0.3, 0.0), q(0.15, 0.25), q(-0.15, 0.25)], shade(c, 0.9), 0.04 * s, 0.1);
                limb(cv, q(0.0, 0.28), q(0.0, 0.38), 0.08 * s, 0.08 * s, c, 0.3);
                limb(cv, q(-0.1, 0.33), q(0.38, 1.0), 0.05 * s, 0.035 * s, shade(c, 0.85), 0.4);
                poly(cv, &[q(-0.06, 0.32), q(0.16, 0.32), q(0.2, 0.62), q(0.02, 0.6)], c, 0.02 * s, 0.2);
                return;
            }
            poly(cv, &[q(-0.7, 0.02), q(-0.6, 0.0), q(0.02, 0.22), q(-0.02, 0.32)], shade(c, 0.85), 0.03 * s, 0.1);
            let elev = if heavy { 0.42 } else { 0.06 };
            let (br, len) = if heavy { (0.09, 0.62) } else { (0.045, 0.75) };
            limb(cv, q(-0.25, 0.36), q(len, 0.38 + elev), br * s, br * 0.75 * s, shade(c, 0.95), 0.4);
            limb(cv, q(-0.2, 0.32), q(0.25, 0.33 + elev * 0.4), 0.05 * s, 0.05 * s, shade(c, 0.8), 0.3);
            let w = q(0.0, 0.22);
            wheel(cv, w.0, w.1, 0.22 * s, [0x3A, 0x3C, 0x3A], shade(c, 1.1), 12);
            if !heavy {
                poly(cv, &[q(-0.05, 0.14), q(0.1, 0.12), q(0.12, 0.62), q(-0.04, 0.66)], c, 0.03 * s, 0.15);
            }
        }
        ArtEra::SciFi => {
            poly(cv, &[q(-0.4, 0.0), q(0.4, 0.0), q(0.3, 0.22), q(-0.3, 0.22)], [0x6E, 0x74, 0x7C], 0.06 * s, 0.4);
            let d = q(0.0, 0.36);
            ell(cv, d.0, d.1, 0.2 * s, 0.17 * s, [0xA8, 0xAE, 0xB6], 0.6);
            let tip = if anti_air { q(0.3, 1.0) } else { q(0.7, 0.5) };
            limb(cv, q(0.05, 0.4), tip, 0.06 * s, 0.04 * s, [0x5A, 0x60, 0x6A], 0.6);
            glow(cv, tip, (tip.0 + 0.01, tip.1), 0.06 * s, [0x6F, 0xC8, 0xFF]);
        }
        _ => {
            // Torsion catapult (onager): heavy frame, throwing arm, stone in the sling.
            poly(cv, &[q(-0.5, 0.06), q(0.5, 0.06), q(0.5, 0.16), q(-0.5, 0.16)], WOOD, 0.03 * s, 0.0);
            for wx in [-0.32f32, 0.32] {
                let w = q(wx, 0.1);
                wheel(cv, w.0, w.1, 0.1 * s, DARKWOOD, WOOD, 6);
            }
            poly(cv, &[q(0.1, 0.16), q(0.22, 0.16), q(0.2, 0.58), q(0.12, 0.58)], WOOD, 0.02 * s, 0.0);
            rod(cv, q(0.1, 0.54), q(0.26, 0.54), 0.045 * s, DARKWOOD);
            limb(cv, q(-0.2, 0.22), q(0.42, 0.94), 0.04 * s, 0.03 * s, WOOD, 0.1);
            let c = q(-0.2, 0.22);
            ell(cv, c.0, c.1, 0.07 * s, 0.06 * s, [0x8A, 0x7A, 0x5E], 0.0);
            rod(cv, q(0.42, 0.94), q(0.35, 0.72), 0.012 * s, [0xC8, 0xB8, 0x90]);
            let st = q(0.35, 0.7);
            ell(cv, st.0, st.1, 0.05 * s, 0.05 * s, [0x8E, 0x8A, 0x82], 0.2);
        }
    }
}

fn track_run(cv: &mut Canvas, pts: &[P], wheels: &[(P, f32)], body: C, s: f32) {
    poly(cv, pts, [0x34, 0x32, 0x2E], 0.04 * s, 0.2);
    for &(w, rr) in wheels {
        ell(cv, w.0, w.1, rr, rr, shade(body, 0.75), 0.3);
        ell(cv, w.0, w.1, rr * 0.35, rr * 0.35, shade(body, 0.95), 0.4);
    }
}

fn tank_model(cv: &mut Canvas, x: f32, fy: f32, s: f32, kind: &str, body: C) {
    let q = move |dx: f32, up: f32| (x + dx * s, fy - up * s);
    match kind {
        "tank_box" => {
            let wheels: Vec<(P, f32)> = (0..6).map(|i| (q(-0.42 + i as f32 * 0.17, 0.08), 0.06 * s)).collect();
            track_run(cv, &[q(-0.56, 0.18), q(0.56, 0.18), q(0.6, 0.06), q(0.5, 0.0), q(-0.5, 0.0), q(-0.6, 0.06)], &wheels, body, s);
            poly(cv, &[q(-0.6, 0.16), q(0.5, 0.16), q(0.64, 0.3), q(0.58, 0.5), q(0.42, 0.62), q(-0.5, 0.62), q(-0.62, 0.5)], body, 0.06 * s, 0.25);
            poly(cv, &[q(-0.1, 0.62), q(0.25, 0.62), q(0.22, 0.74), q(-0.07, 0.74)], shade(body, 1.05), 0.03 * s, 0.25);
            limb(cv, q(0.56, 0.36), q(0.78, 0.36), 0.035 * s, 0.03 * s, IRON, 0.5);
            for i in 0..4 {
                let a = q(-0.4 + i as f32 * 0.22, 0.4);
                ellf(cv, a.0, a.1, 0.022 * s, 0.02 * s, BLACK, 0.9);
            }
        }
        "tank_turret_light" => {
            let wheels: Vec<(P, f32)> = (0..5).map(|i| (q(-0.36 + i as f32 * 0.15, 0.08), 0.05 * s)).collect();
            track_run(cv, &[q(-0.5, 0.2), q(0.3, 0.26), q(0.52, 0.22), q(0.5, 0.06), q(0.38, 0.0), q(-0.44, 0.0), q(-0.52, 0.08)], &wheels, body, s);
            let idler = q(0.4, 0.17);
            ell(cv, idler.0, idler.1, 0.12 * s, 0.12 * s, shade(body, 0.8), 0.2);
            poly(cv, &[q(-0.48, 0.2), q(0.3, 0.24), q(0.42, 0.3), q(0.3, 0.44), q(-0.3, 0.46), q(-0.5, 0.36)], body, 0.05 * s, 0.25);
            poly(cv, &[q(-0.66, 0.08), q(-0.48, 0.18), q(-0.48, 0.3), q(-0.66, 0.14)], shade(body, 0.85), 0.02 * s, 0.1);
            poly(cv, &[q(-0.14, 0.45), q(0.14, 0.45), q(0.12, 0.66), q(-0.02, 0.72), q(-0.12, 0.66)], shade(body, 1.05), 0.06 * s, 0.35);
            limb(cv, q(0.1, 0.58), q(0.32, 0.58), 0.025 * s, 0.022 * s, IRON, 0.5);
        }
        "tank_cab" => {
            let wheels: Vec<(P, f32)> = (0..6).map(|i| (q(-0.42 + i as f32 * 0.16, 0.08), 0.05 * s)).collect();
            track_run(cv, &[q(-0.55, 0.3), q(0.4, 0.3), q(0.6, 0.12), q(0.5, 0.0), q(-0.5, 0.0), q(-0.6, 0.12)], &wheels, body, s);
            poly(cv, &[q(-0.4, 0.28), q(0.4, 0.28), q(0.45, 0.4), q(-0.1, 0.4)], body, 0.04 * s, 0.2);
            poly(cv, &[q(-0.5, 0.28), q(-0.08, 0.28), q(-0.1, 0.62), q(-0.48, 0.62)], shade(body, 1.05), 0.05 * s, 0.25);
            for i in 0..2 {
                let a = q(-0.4 + i as f32 * 0.2, 0.48);
                ellf(cv, a.0, a.1, 0.02 * s, 0.02 * s, BLACK, 0.9);
            }
        }
        _ => {
            // Rhomboid: tracks running round the whole hull, gun sponson on the side.
            let outer = [q(-0.5, 0.0), q(0.32, 0.0), q(0.6, 0.2), q(0.72, 0.46), q(0.6, 0.56), q(-0.5, 0.56), q(-0.66, 0.44), q(-0.62, 0.12)];
            poly(cv, &outer, [0x3A, 0x36, 0x30], 0.05 * s, 0.15);
            let inner = [q(-0.46, 0.08), q(0.3, 0.08), q(0.54, 0.24), q(0.6, 0.44), q(0.54, 0.48), q(-0.46, 0.48), q(-0.58, 0.4), q(-0.55, 0.15)];
            poly(cv, &inner, body, 0.05 * s, 0.2);
            for i in 0..9 {
                let p0 = q(-0.44 + i as f32 * 0.1, 0.46);
                ellf(cv, p0.0, p0.1, 0.008 * s, 0.008 * s, shade(body, 0.6), 0.8);
            }
            poly(cv, &[q(-0.15, 0.12), q(0.2, 0.12), q(0.26, 0.24), q(0.2, 0.4), q(-0.15, 0.4), q(-0.2, 0.26)], shade(body, 1.1), 0.05 * s, 0.25);
            limb(cv, q(0.2, 0.28), q(0.42, 0.3), 0.03 * s, 0.026 * s, IRON, 0.5);
            poly(cv, &[q(0.2, 0.56), q(0.45, 0.56), q(0.42, 0.66), q(0.22, 0.66)], shade(body, 0.95), 0.02 * s, 0.2);
        }
    }
}

fn truck(cv: &mut Canvas, x: f32, fy: f32, s: f32, body: C, armoured: bool) {
    let q = move |dx: f32, up: f32| (x + dx * s, fy - up * s);
    let tyre = [0x2A, 0x28, 0x26];
    if armoured {
        poly(cv, &[q(-0.5, 0.14), q(0.42, 0.14), q(0.6, 0.24), q(0.55, 0.4), q(-0.5, 0.42)], body, 0.05 * s, 0.25);
        poly(cv, &[q(-0.25, 0.42), q(0.1, 0.42), q(0.08, 0.58), q(-0.22, 0.58)], shade(body, 1.05), 0.06 * s, 0.3);
        limb(cv, q(0.05, 0.5), q(0.32, 0.52), 0.02 * s, 0.018 * s, IRON, 0.4);
    } else {
        poly(cv, &[q(-0.6, 0.14), q(0.1, 0.14), q(0.1, 0.3), q(-0.6, 0.3)], shade(body, 0.85), 0.02 * s, 0.1);
        poly(cv, &[q(-0.62, 0.3), q(0.08, 0.3), q(0.06, 0.58), q(-0.25, 0.64), q(-0.6, 0.58)], CANVAS, 0.08 * s, 0.0);
        for i in 0..3 {
            let xx = -0.5 + i as f32 * 0.22;
            rod(cv, q(xx, 0.31), q(xx, 0.6), 0.008 * s, shade(CANVAS, 0.8));
        }
        poly(cv, &[q(0.12, 0.14), q(0.32, 0.14), q(0.32, 0.5), q(0.14, 0.5)], body, 0.03 * s, 0.2);
        polyf(cv, &[q(0.2, 0.42), q(0.3, 0.42), q(0.3, 0.34), q(0.2, 0.34)], [0x3A, 0x4A, 0x52], 1.0);
        poly(cv, &[q(0.32, 0.14), q(0.56, 0.14), q(0.56, 0.32), q(0.32, 0.34)], shade(body, 1.05), 0.04 * s, 0.2);
    }
    for wx in [-0.4f32, 0.42] {
        let w = q(wx, 0.12);
        ell(cv, w.0, w.1, 0.11 * s, 0.12 * s, tyre, 0.2);
        wheel(cv, w.0, w.1, 0.07 * s, shade(body, 0.8), shade(body, 1.05), 6);
    }
}

fn wagon(cv: &mut Canvas, x: f32, fy: f32, s: f32) {
    let q = move |dx: f32, up: f32| (x + dx * s, fy - up * s);
    poly(cv, &[q(-0.5, 0.2), q(0.25, 0.2), q(0.25, 0.32), q(-0.5, 0.32)], WOOD, 0.02 * s, 0.0);
    poly(cv, &[q(-0.5, 0.32), q(0.25, 0.32), q(0.2, 0.55), q(-0.12, 0.62), q(-0.45, 0.55)], CANVAS, 0.1 * s, 0.0);
    rod(cv, q(0.25, 0.24), q(0.55, 0.18), 0.025 * s, DARKWOOD);
    let a = q(-0.36, 0.16);
    wheel(cv, a.0, a.1, 0.16 * s, IRON, WOOD, 10);
    let b = q(0.12, 0.13);
    wheel(cv, b.0, b.1, 0.13 * s, IRON, WOOD, 10);
}

/// Square sail (or striped sail) with a belly of wind.
fn sail(cv: &mut Canvas, a: P, b: P, belly: f32, c: C, stripe: Option<C>) {
    cv.fill((a.0, a.1, b.0, b.1 + belly), |sx, sy| {
        let t = (sx - a.0) / (b.0 - a.0);
        if !(0.0..=1.0).contains(&t) || sy < a.1 || sy > b.1 + (std::f32::consts::PI * t).sin() * belly {
            return None;
        }
        let c2 = match stripe {
            Some(s2) if ((t * 6.0) as i32) % 2 == 0 => s2,
            _ => c,
        };
        Some((lit(c2, (t - 0.5) * 0.7, 0.0, 0.9, 0.0), 1.0))
    });
}

fn rect_flag(cv: &mut Canvas, at: P, s: f32, c: C) {
    poly(cv, &[at, (at.0 - 0.14 * s, at.1 + 0.01 * s), (at.0 - 0.13 * s, at.1 + 0.08 * s), (at.0, at.1 + 0.07 * s)], c, 0.01 * s, 0.0);
}

#[allow(clippy::too_many_arguments)]
fn ship_model(cv: &mut Canvas, x: f32, fy: f32, s: f32, era: ArtEra, sprite: Option<SpriteKind>, fac: C, canvas_col: C) {
    let q = move |dx: f32, up: f32| (x + dx * s, fy - up * s);
    let w = q(-0.05, 0.0);
    ellf(cv, w.0, w.1, 0.72 * s, 0.05 * s, [0xE8, 0xF0, 0xF2], 0.55);
    use SpriteKind as K;
    if era == ArtEra::Ancient || sprite == Some(K::AncientGalley) {
        for i in 0..9 {
            let ox = -0.42 + i as f32 * 0.1;
            rod(cv, q(ox, 0.12), q(ox - 0.08, -0.04), 0.012 * s, [0xA8, 0x86, 0x5A]);
        }
        poly(cv, &[q(-0.6, 0.3), q(-0.5, 0.2), q(0.5, 0.18), q(0.72, 0.06), q(0.58, 0.22), q(0.62, 0.3)], [0x6A, 0x46, 0x2A], 0.05 * s, 0.1);
        rod(cv, q(-0.5, 0.26), q(0.6, 0.26), 0.02 * s, fac);
        let eye = q(0.55, 0.24);
        ellf(cv, eye.0, eye.1, 0.02 * s, 0.015 * s, WHITE, 1.0);
        rod(cv, q(0.0, 0.28), q(0.0, 1.05), 0.03 * s, DARKWOOD);
        rod(cv, q(-0.32, 0.98), q(0.32, 0.98), 0.02 * s, DARKWOOD);
        sail(cv, q(-0.3, 0.98), q(0.3, 0.45), 0.06 * s, canvas_col, Some(fac));
        return;
    }
    match era {
        ArtEra::Industrial => {
            let grey = [0x7A, 0x80, 0x86];
            let carrier = sprite == Some(K::AircraftCarrier);
            let small = sprite == Some(K::Gunboat);
            let len = if small { 0.62 } else { 0.72 };
            poly(cv, &[q(-len, 0.22), q(len + 0.04, 0.24), q(len - 0.08, 0.0), q(-len + 0.06, 0.0)], grey, 0.05 * s, 0.2);
            rod(cv, q(-len + 0.04, 0.07), q(len - 0.08, 0.07), 0.04 * s, [0x5A, 0x34, 0x2E]);
            if carrier {
                poly(cv, &[q(-0.72, 0.22), q(0.72, 0.24), q(0.7, 0.3), q(-0.72, 0.3)], [0x6A, 0x6C, 0x6A], 0.02 * s, 0.1);
                poly(cv, &[q(0.2, 0.3), q(0.36, 0.3), q(0.34, 0.52), q(0.22, 0.52)], shade(grey, 1.05), 0.02 * s, 0.2);
                return;
            }
            poly(cv, &[q(-0.2, 0.22), q(0.22, 0.22), q(0.2, 0.42), q(-0.18, 0.42)], shade(grey, 1.08), 0.03 * s, 0.2);
            let funnels = if small { 3 } else { 2 };
            for i in 0..funnels {
                let fx = -0.12 + i as f32 * 0.12;
                limb(cv, q(fx, 0.4), q(fx - 0.01, 0.62), 0.045 * s, 0.045 * s, [0x4A, 0x4C, 0x50], 0.3);
                let sm = q(fx - 0.04, 0.72);
                ellf(cv, sm.0, sm.1, 0.06 * s, 0.035 * s, [0x9A, 0x9A, 0x9A], 0.5);
            }
            rod(cv, q(0.14, 0.42), q(0.14, 0.95), 0.016 * s, [0x5A, 0x5E, 0x62]);
            rod(cv, q(0.1, 0.42), q(0.14, 0.8), 0.01 * s, [0x5A, 0x5E, 0x62]);
            rod(cv, q(0.18, 0.42), q(0.14, 0.8), 0.01 * s, [0x5A, 0x5E, 0x62]);
            let turrets: &[f32] = if small { &[0.42] } else { &[-0.5, -0.32, 0.36, 0.52] };
            for &t in turrets {
                let tc = q(t, 0.27);
                ell(cv, tc.0, tc.1, 0.07 * s, 0.05 * s, shade(grey, 1.05), 0.3);
                let dir = if t > 0.0 { 1.0 } else { -1.0 };
                limb(cv, q(t, 0.28), q(t + dir * 0.16, 0.3), 0.014 * s, 0.012 * s, [0x4A, 0x4C, 0x50], 0.3);
            }
            rect_flag(cv, q(0.14, 0.97), s, fac);
        }
        _ => match sprite {
            Some(K::Monitor) => {
                poly(cv, &[q(-0.66, 0.12), q(0.68, 0.12), q(0.6, 0.0), q(-0.6, 0.0)], [0x3A, 0x3C, 0x40], 0.03 * s, 0.2);
                limb(cv, q(0.0, 0.14), q(0.0, 0.32), 0.16 * s, 0.16 * s, [0x4A, 0x4C, 0x52], 0.5);
                let t = q(0.0, 0.32);
                ellf(cv, t.0, t.1, 0.16 * s, 0.03 * s, [0x5A, 0x5C, 0x62], 1.0);
                let port = q(0.12, 0.22);
                ellf(cv, port.0, port.1, 0.03 * s, 0.03 * s, BLACK, 1.0);
                limb(cv, q(0.3, 0.12), q(0.3, 0.42), 0.03 * s, 0.03 * s, BLACK, 0.2);
                rod(cv, q(-0.5, 0.12), q(-0.5, 0.52), 0.01 * s, DARKWOOD);
                rect_flag(cv, q(-0.5, 0.5), s, fac);
            }
            Some(K::RiverIronclad) | Some(K::Gunboat) => {
                let ironclad = sprite == Some(K::RiverIronclad);
                poly(cv, &[q(-0.66, 0.14), q(0.66, 0.16), q(0.58, 0.0), q(-0.6, 0.0)], [0x4A, 0x40, 0x36], 0.03 * s, 0.1);
                if ironclad {
                    poly(cv, &[q(-0.46, 0.14), q(0.42, 0.14), q(0.3, 0.42), q(-0.34, 0.42)], [0x4E, 0x50, 0x56], 0.04 * s, 0.4);
                    for i in 0..3 {
                        let a = q(-0.25 + i as f32 * 0.2, 0.26);
                        ellf(cv, a.0, a.1, 0.025 * s, 0.022 * s, BLACK, 1.0);
                    }
                    limb(cv, q(0.0, 0.42), q(0.0, 0.7), 0.045 * s, 0.045 * s, BLACK, 0.2);
                } else {
                    poly(cv, &[q(-0.3, 0.16), q(0.2, 0.16), q(0.2, 0.32), q(-0.3, 0.32)], [0xC8, 0xC0, 0xA8], 0.02 * s, 0.0);
                    limb(cv, q(-0.05, 0.32), q(-0.05, 0.66), 0.04 * s, 0.04 * s, BLACK, 0.2);
                    rod(cv, q(0.35, 0.16), q(0.35, 0.9), 0.016 * s, DARKWOOD);
                    limb(cv, q(0.45, 0.2), q(0.62, 0.22), 0.025 * s, 0.02 * s, IRON, 0.4);
                }
                let sm = q(-0.1, 0.8);
                ellf(cv, sm.0, sm.1, 0.08 * s, 0.05 * s, [0x8A, 0x8A, 0x8A], 0.5);
                rect_flag(cv, q(0.35, 0.92), s, fac);
            }
            _ => {
                // Ship of the line: chequered gun decks, three masts under square sails.
                let hull = [0x4A, 0x32, 0x22];
                poly(cv, &[q(-0.62, 0.42), q(-0.5, 0.16), q(0.5, 0.14), q(0.72, 0.36), q(0.56, 0.34), q(0.5, 0.3), q(-0.4, 0.32)], hull, 0.05 * s, 0.1);
                for row in [0.21f32, 0.28] {
                    rod(cv, q(-0.48, row), q(0.5, row - 0.01), 0.03 * s, [0xC8, 0xA0, 0x48]);
                    for i in 0..8 {
                        let a = q(-0.4 + i as f32 * 0.11, row);
                        ellf(cv, a.0, a.1, 0.013 * s, 0.011 * s, BLACK, 1.0);
                    }
                }
                rod(cv, q(0.55, 0.36), q(0.85, 0.5), 0.016 * s, DARKWOOD);
                for (mx, top) in [(-0.32f32, 1.0f32), (0.06, 1.12), (0.4, 0.9)] {
                    rod(cv, q(mx, 0.3), q(mx, top), 0.022 * s, DARKWOOD);
                    for (y0, y1, w) in [(top - 0.08, top - 0.32, 0.15f32), (top - 0.36, top - 0.66, 0.19)] {
                        if y1 < 0.36 {
                            continue;
                        }
                        sail(cv, q(mx - w, y0), q(mx + w, y1), 0.04 * s, canvas_col, None);
                    }
                }
                rect_flag(cv, q(0.06, 1.14), s, fac);
            }
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn aircraft(cv: &mut Canvas, x: f32, y: f32, s: f32, body: C, mark: C, kind: &str, bomber: bool) {
    let q = move |dx: f32, up: f32| (x + dx * s, y - up * s);
    if kind == "airship" {
        let (cx, cy) = q(0.0, 0.0);
        cv.fill((cx - 0.8 * s, cy - 0.22 * s, cx + 0.8 * s, cy + 0.22 * s), |sx, sy| {
            let (dx, dy) = ((sx - cx) / (0.78 * s), (sy - cy) / (0.2 * s));
            let d2 = dx * dx + dy * dy;
            (d2 <= 1.0).then(|| {
                let ring = if (dx * 7.0).fract().abs() < 0.06 { 0.85 } else { 1.0 };
                (lit(shade([0xB4, 0xB6, 0xB0], ring), dx * 0.4, dy, (1.0 - d2).sqrt(), 0.4), 1.0)
            })
        });
        poly(cv, &[q(-0.6, 0.05), q(-0.82, 0.24), q(-0.76, 0.0)], [0x9A, 0x9C, 0x96], 0.01 * s, 0.2);
        poly(cv, &[q(-0.6, -0.05), q(-0.82, -0.24), q(-0.76, 0.0)], [0x8A, 0x8C, 0x86], 0.01 * s, 0.2);
        poly(cv, &[q(-0.1, -0.2), q(0.2, -0.2), q(0.17, -0.28), q(-0.07, -0.28)], [0x6A, 0x6A, 0x64], 0.02 * s, 0.2);
        let m = q(-0.66, 0.0);
        ellf(cv, m.0, m.1, 0.04 * s, 0.05 * s, mark, 1.0);
        return;
    }
    let sc = if bomber { 1.25 } else { 1.0 };
    let q2 = move |dx: f32, up: f32| q(dx * sc, up * sc);
    let wing = mix(body, [0xD8, 0xD0, 0xB0], 0.3);
    let mono = kind == "monoplane";
    // Side elevation: wings seen edge-on, slightly from above, so their upper surface shows.
    let wing_at = |cv: &mut Canvas, up: f32, x0: f32, x1: f32, f: f32| {
        let pts = [q2(x0, up + 0.035), q2(x1 - 0.03, up + 0.05), q2(x1, up + 0.02), q2(x1 - 0.02, up - 0.01), q2(x0 + 0.02, up - 0.015)];
        poly(cv, &pts, shade(wing, f), 0.025 * s, 0.2);
    };
    let (top, low) = if mono { (0.06, None) } else if bomber { (0.24, Some(-0.12)) } else { (0.22, Some(-0.1)) };
    if let Some(l) = low {
        wing_at(cv, l, -0.2, 0.22, 0.82);
    }
    // Fuselage with tailplane, fin and rudder.
    let fus = [q2(-0.64, 0.07), q2(-0.2, 0.1), q2(0.3, 0.1), q2(0.38, 0.06), q2(0.38, -0.07), q2(0.3, -0.1), q2(-0.2, -0.09), q2(-0.64, 0.01)];
    poly(cv, &fus, body, 0.06 * s, 0.25);
    poly(cv, &[q2(-0.64, 0.04), q2(-0.6, 0.2), q2(-0.52, 0.2), q2(-0.48, 0.06)], shade(body, 1.05), 0.02 * s, 0.15);
    poly(cv, &[q2(-0.7, 0.01), q2(-0.44, 0.04), q2(-0.44, -0.01), q2(-0.7, -0.03)], shade(wing, 0.9), 0.015 * s, 0.1);
    // National markings on the rudder and the fuselage side.
    rod(cv, q2(-0.6, 0.06), q2(-0.56, 0.18), 0.025 * s * sc, mark);
    let m = q2(-0.28, 0.0);
    ellf(cv, m.0, m.1, 0.05 * s * sc, 0.05 * s * sc, WHITE, 1.0);
    ellf(cv, m.0, m.1, 0.032 * s * sc, 0.032 * s * sc, mark, 1.0);
    // Engine cowling, propeller disc, pilot.
    let nose = q2(0.38, 0.0);
    ell(cv, nose.0, nose.1, 0.05 * s * sc, 0.085 * s * sc, [0x6A, 0x6C, 0x70], 0.6);
    let prop = q2(0.43, 0.0);
    ellf(cv, prop.0, prop.1, 0.016 * s, 0.2 * s * sc, [0x4A, 0x40, 0x34], 0.45);
    let hub = q2(0.44, 0.0);
    ell(cv, hub.0, hub.1, 0.018 * s, 0.022 * s, [0x5A, 0x5C, 0x60], 0.5);
    let pilot = q2(0.02, 0.14);
    ell(cv, pilot.0, pilot.1, 0.035 * s, 0.04 * s, [0x5A, 0x42, 0x2E], 0.3);
    if bomber {
        let pilot2 = q2(-0.2, 0.13);
        ell(cv, pilot2.0, pilot2.1, 0.03 * s, 0.035 * s, [0x5A, 0x42, 0x2E], 0.3);
    }
    // Undercarriage.
    rod(cv, q2(0.12, -0.08), q2(0.16, -0.24), 0.012 * s, DARKWOOD);
    rod(cv, q2(0.24, -0.08), q2(0.16, -0.24), 0.012 * s, DARKWOOD);
    let wh = q2(0.16, -0.26);
    ell(cv, wh.0, wh.1, 0.05 * s * sc, 0.05 * s * sc, [0x2A, 0x28, 0x26], 0.2);
    if let Some(l) = low {
        for xx in [-0.14f32, 0.12] {
            rod(cv, q2(xx, l + 0.02), q2(xx + 0.02, top), 0.012 * s, DARKWOOD);
        }
        if bomber {
            let en = q2(-0.02, (top + l) / 2.0 - 0.02);
            ell(cv, en.0, en.1, 0.08 * s, 0.045 * s, shade(body, 0.85), 0.3);
        }
    }
    wing_at(cv, top, -0.2, 0.24, 1.0);
    if !mono {
        let mk = q2(-0.06, top + 0.02);
        ellf(cv, mk.0, mk.1, 0.04 * s * sc, 0.012 * s * sc, mark, 0.9);
    }
}

#[allow(clippy::too_many_arguments)]
fn spaceship(cv: &mut Canvas, x: f32, y: f32, s: f32, sprite: Option<SpriteKind>, class: UnitClass, team: C) {
    let q = move |dx: f32, up: f32| (x + dx * s, y - up * s);
    let hull = [0xA8, 0xAE, 0xB6];
    use SpriteKind as K;
    let (len, wid, dark) = match sprite {
        Some(K::SpaceCorvette) => (0.42, 0.11, false),
        Some(K::SpaceFrigate) => (0.52, 0.13, false),
        Some(K::SpaceDestroyer) => (0.62, 0.15, false),
        Some(K::SpaceCruiser) => (0.72, 0.18, false),
        Some(K::SpaceDreadnought) => (0.82, 0.22, false),
        Some(K::SpaceStealth) => (0.55, 0.14, true),
        _ => match class {
            UnitClass::AirFighter | UnitClass::AirBomber | UnitClass::Infantry | UnitClass::Skirmisher => (0.38, 0.1, false),
            UnitClass::Naval | UnitClass::Armor => (0.7, 0.18, false),
            _ => (0.55, 0.14, false),
        },
    };
    if sprite == Some(K::SpaceStation) || class == UnitClass::Fortification {
        ell(cv, x, y, 0.58 * s, 0.14 * s, [0x7A, 0x80, 0x88], 0.4);
        ellf(cv, x, y, 0.42 * s, 0.09 * s, [0x05, 0x06, 0x0A], 1.0);
        ell(cv, x, y - 0.04 * s, 0.24 * s, 0.24 * s, hull, 0.5);
        for i in 0..6 {
            let a = i as f32 * 1.047;
            ellf(cv, x + a.cos() * 0.5 * s, y + a.sin() * 0.12 * s, 0.02 * s, 0.02 * s, [0xFF, 0xD8, 0x7A], 1.0);
        }
        return;
    }
    let c = if dark { [0x3A, 0x40, 0x48] } else { hull };
    glow(cv, q(-len - 0.02, 0.0), q(-len - 0.06, 0.0), wid * 0.9 * s, [0x6F, 0xB8, 0xFF]);
    let body = [q(-len, wid), q(len * 0.35, wid * 0.8), q(len, 0.02), q(len, -0.02), q(len * 0.35, -wid * 0.9), q(-len, -wid)];
    poly(cv, &body, c, wid * 0.9 * s, 0.5);
    rod(cv, q(-len * 0.85, 0.0), q(len * 0.5, 0.0), 0.02 * s, team);
    poly(cv, &[q(-len * 0.5, wid * 0.6), q(-len * 0.1, wid * 0.6), q(-len * 0.15, wid * 1.6), q(-len * 0.42, wid * 1.6)], shade(c, 1.05), 0.03 * s, 0.5);
    let br = q(-len * 0.2, wid * 1.3);
    ellf(cv, br.0, br.1, 0.03 * s, 0.015 * s, [0x8A, 0xC8, 0xFF], 1.0);
    for i in 0..4 {
        let t = -len * 0.7 + i as f32 * len * 0.35;
        rod(cv, q(t, wid * 0.7), q(t, -wid * 0.7), 0.006 * s, shade(c, 0.7));
    }
}

fn hover_tank(cv: &mut Canvas, r: f32, fy: f32, c: C) {
    let y = fy - 0.1 * r;
    glow(cv, (-0.45 * r, fy - 0.02 * r), (0.45 * r, fy - 0.02 * r), 0.04 * r, [0x8A, 0xD8, 0xFF]);
    poly(cv, &[(-0.6 * r, y), (0.55 * r, y), (0.68 * r, y - 0.12 * r), (0.5 * r, y - 0.26 * r), (-0.5 * r, y - 0.28 * r), (-0.64 * r, y - 0.12 * r)], c, 0.1 * r, 0.5);
    poly(cv, &[(-0.25 * r, y - 0.27 * r), (0.2 * r, y - 0.27 * r), (0.15 * r, y - 0.42 * r), (-0.2 * r, y - 0.42 * r)], shade(c, 1.05), 0.06 * r, 0.5);
    limb(cv, (0.12 * r, y - 0.34 * r), (0.62 * r, y - 0.38 * r), 0.03 * r, 0.025 * r, shade(c, 0.6), 0.4);
}

fn winged_beast(cv: &mut Canvas, x: f32, y: f32, s: f32, c: C, eagle: bool) {
    let q = move |dx: f32, up: f32| (x + dx * s, y - up * s);
    poly(cv, &[q(-0.05, 0.05), q(-0.55, 0.42), q(-0.4, 0.2), q(-0.7, 0.18), q(-0.3, 0.0)], shade(c, 0.7), 0.04 * s, 0.0);
    limb(cv, q(-0.3, 0.0), q(0.2, 0.05), 0.1 * s, 0.08 * s, c, 0.1);
    if eagle {
        let hd = q(0.28, 0.1);
        ell(cv, hd.0, hd.1, 0.08 * s, 0.07 * s, [0xEE, 0xEA, 0xE0], 0.0);
        poly(cv, &[q(0.34, 0.12), q(0.42, 0.06), q(0.34, 0.05)], GOLD, 0.01 * s, 0.2);
        poly(cv, &[q(-0.3, 0.0), q(-0.5, 0.06), q(-0.48, -0.06)], c, 0.02 * s, 0.0);
    } else {
        limb(cv, q(0.18, 0.06), q(0.38, 0.22), 0.05 * s, 0.03 * s, c, 0.1);
        limb(cv, q(0.38, 0.22), q(0.5, 0.16), 0.04 * s, 0.02 * s, c, 0.1);
        limb(cv, q(-0.3, 0.0), q(-0.62, -0.1), 0.04 * s, 0.01 * s, c, 0.0);
    }
    poly(cv, &[q(0.0, 0.05), q(-0.2, -0.45), q(-0.05, -0.25), q(0.15, -0.4), q(0.12, 0.0)], c, 0.05 * s, 0.0);
}

fn fortification(cv: &mut Canvas, r: f32, fy: f32, era: ArtEra, k: &Kit, sprite: Option<SpriteKind>) {
    let q = move |dx: f32, up: f32| (dx * r, fy - up * r);
    let coastal = sprite == Some(SpriteKind::CoastalBattery);
    match era {
        ArtEra::Gunpowder => {
            poly(cv, &[q(-0.6, 0.0), q(0.6, 0.0), q(0.42, 0.28), q(-0.42, 0.3)], [0x6E, 0x74, 0x44], 0.12 * r, 0.0);
            for i in 0..4 {
                let xx = -0.36 + i as f32 * 0.24;
                limb(cv, q(xx, 0.28), q(xx, 0.4), 0.07 * r, 0.07 * r, [0x8A, 0x76, 0x52], 0.0);
            }
            limb(cv, q(0.0, 0.36), q(0.5, 0.42), 0.05 * r, 0.04 * r, IRON, 0.6);
            if coastal {
                limb(cv, q(-0.3, 0.38), q(0.2, 0.44), 0.05 * r, 0.04 * r, IRON, 0.6);
            }
        }
        ArtEra::Industrial => {
            for i in 0..7 {
                let xx = -0.5 + i as f32 * 0.16;
                let a = q(xx, 0.06);
                ell(cv, a.0, a.1, 0.09 * r, 0.06 * r, [0xA8, 0x9A, 0x74], 0.0);
                let b = q(xx + 0.08, 0.15);
                ell(cv, b.0, b.1, 0.09 * r, 0.06 * r, [0x9C, 0x8E, 0x6A], 0.0);
            }
            poly(cv, &[q(-0.34, 0.18), q(0.34, 0.18), q(0.3, 0.5), q(0.0, 0.58), q(-0.3, 0.5)], [0x9A, 0x96, 0x8C], 0.12 * r, 0.1);
            polyf(cv, &[q(-0.14, 0.36), q(0.18, 0.36), q(0.18, 0.31), q(-0.14, 0.31)], [0x12, 0x12, 0x12], 1.0);
            if coastal {
                limb(cv, q(0.1, 0.42), q(0.62, 0.52), 0.05 * r, 0.04 * r, shade(k.coat, 0.7), 0.4);
            }
        }
        ArtEra::SciFi => {
            let d = q(0.0, 0.2);
            ell(cv, d.0, d.1, 0.48 * r, 0.3 * r, [0x8A, 0x92, 0x9C], 0.5);
            polyf(cv, &[q(-0.2, 0.3), q(0.25, 0.3), q(0.25, 0.25), q(-0.2, 0.25)], [0x6F, 0xC8, 0xFF], 1.0);
            limb(cv, q(0.1, 0.42), q(0.55, 0.5), 0.04 * r, 0.03 * r, [0x5A, 0x60, 0x6A], 0.5);
        }
        _ => {
            let stone = [0x9A, 0x94, 0x88];
            cv.fill((-0.32 * r, fy - 0.83 * r, 0.32 * r, fy), |sx, sy| {
                let t = sx / (0.3 * r);
                if t.abs() > 1.0 {
                    return None;
                }
                let course = (fy - sy) / (0.07 * r);
                let row = course as i32;
                let col = ((sx / (0.11 * r)) + if row % 2 == 0 { 0.5 } else { 0.0 }).floor() as i32;
                let c = if course.fract() < 0.12 { shade(stone, 0.65) } else { shade(stone, 0.9 + h01(col, row, 4) * 0.2) };
                Some((lit(c, t, 0.0, (1.0 - t * t).sqrt(), 0.0), 1.0))
            });
            for i in 0..4 {
                let xx = -0.27 + i as f32 * 0.18;
                poly(cv, &[q(xx, 0.82), q(xx + 0.1, 0.82), q(xx + 0.1, 0.92), q(xx, 0.92)], stone, 0.02 * r, 0.0);
            }
            polyf(cv, &[q(0.02, 0.5), q(0.08, 0.5), q(0.08, 0.62), q(0.02, 0.62)], [0x14, 0x12, 0x10], 1.0);
            let door = q(0.0, 0.1);
            ellf(cv, door.0, door.1, 0.09 * r, 0.1 * r, [0x2A, 0x22, 0x1A], 1.0);
        }
    }
}

// ------------------------------------------------------------------ faction kits

fn faction_colour(name: &str) -> C {
    match name.to_lowercase().as_str() {
        "blue" => [0x2E, 0x46, 0x7A],
        "red" => [0x9A, 0x2E, 0x26],
        "green" => [0x3E, 0x5A, 0x34],
        "cyan" => [0x3A, 0x7A, 0x8A],
        "yellow" | "gold" => [0x9A, 0x82, 0x3A],
        "white" => [0xD8, 0xD4, 0xCA],
        _ => [0x5A, 0x5A, 0x5E],
    }
}

struct Ctx<'a> {
    era: ArtEra,
    fac: C,
    team: C,
    uniform: Option<&'a UniformDef>,
    seed: &'a str,
}

impl Ctx<'_> {
    fn headgear(&self) -> Option<&str> {
        self.uniform.and_then(|u| u.headgear.as_deref())
    }
}

/// The rank-and-file kit of a faction in an era, with the campaign's uniform applied.
fn base_kit(cx: &Ctx) -> Kit {
    let fac = cx.fac;
    let mut k = match cx.era {
        ArtEra::Ancient => {
            let mut k = Kit::new(fac, SKIN);
            k.style = Coat::Tunic;
            k.lower = Lower::Bare;
            k.hat = Hat::Pot;
            k.hat_col = BRONZE;
            k.armour = Some([0x80, 0x82, 0x84]);
            k.shield = Shield::Oval;
            k.shield_col = fac;
            k.arm = Arm::Spear;
            k.trim = LEATHER;
            k
        }
        ArtEra::Gunpowder => {
            let mut k = Kit::new(fac, [0xE0, 0xDC, 0xD0]);
            k.style = Coat::Tails;
            k.lower = Lower::Gaiters;
            k.hat = Hat::Shako;
            k.hat_col = [0x1C, 0x1D, 0x22];
            k.belts = Belts::Cross;
            k.pack = Some([0x6A, 0x50, 0x3A]);
            k.arm = Arm::Musket;
            k
        }
        ArtEra::Industrial => {
            let drab = mix(fac, [0x6E, 0x6A, 0x50], 0.72);
            let mut k = Kit::new(drab, shade(drab, 0.92));
            k.lower = Lower::Puttees;
            k.hat = Hat::SteelBrim;
            k.hat_col = shade(drab, 0.9);
            k.belts = Belts::Webbing;
            k.trim = [0x6A, 0x54, 0x3A];
            k.pack = Some(shade(drab, 0.85));
            k.arm = Arm::Rifle;
            k.boots = [0x3A, 0x2A, 0x20];
            k
        }
        ArtEra::SciFi => {
            let a = mix(fac, [0xC8, 0xCC, 0xD2], 0.55);
            let mut k = Kit::new(a, shade(a, 0.85));
            k.lower = Lower::Boots;
            k.boots = [0x2A, 0x2C, 0x30];
            k.hat = Hat::SciHelm;
            k.hat_col = shade(a, 1.05);
            k.armour = Some(shade(a, 1.05));
            k.shiny_armour = true;
            k.arm = Arm::Blaster;
            k
        }
        ArtEra::Fantasy => {
            let mut k = Kit::new(fac, [0x4A, 0x44, 0x3A]);
            k.style = Coat::Tunic;
            k.lower = Lower::Boots;
            k.boots = [0x3A, 0x30, 0x26];
            k.hat = Hat::Conical;
            k.hat_col = STEEL;
            k.armour = Some([0x8A, 0x8E, 0x92]);
            k.shield = Shield::Kite;
            k.shield_col = fac;
            k.arm = Arm::Spear;
            k
        }
    };
    if let Some(u) = cx.uniform {
        if let Some(c) = hexc(&u.coat) {
            k.coat = c;
        }
        if let Some(c) = hexc(&u.trousers) {
            k.trousers = c;
        }
        if let Some(c) = hexc(&u.trim) {
            k.trim = c;
        }
        if let Some(h) = u.headgear.as_deref().and_then(Hat::parse) {
            k.hat = h;
        }
        if let Some(c) = hexc(&u.headgear_color) {
            k.hat_col = c;
        }
        match u.coat_style.as_deref() {
            Some("tails") => k.style = Coat::Tails,
            Some("jacket") => k.style = Coat::Jacket,
            Some("greatcoat") => k.style = Coat::Greatcoat,
            Some("tunic") => k.style = Coat::Tunic,
            _ => {}
        }
        match u.legs.as_deref() {
            Some("gaiters") => k.lower = Lower::Gaiters,
            Some("puttees") => k.lower = Lower::Puttees,
            Some("boots") => k.lower = Lower::Boots,
            Some("bare") => k.lower = Lower::Bare,
            Some("trousers") => k.lower = Lower::Trousers,
            _ => {}
        }
        if u.armour.is_some() {
            k.armour = hexc(&u.armour);
        } else if matches!(cx.era, ArtEra::Ancient | ArtEra::Fantasy) {
            k.armour = None;
        }
        match u.shield.as_deref() {
            Some("scutum") => k.shield = Shield::Scutum,
            Some("oval") => k.shield = Shield::Oval,
            Some("round") => k.shield = Shield::Round,
            Some("kite") => k.shield = Shield::Kite,
            Some("none") => k.shield = Shield::None,
            _ => {}
        }
        if let Some(c) = hexc(&u.shield_color) {
            k.shield_col = c;
        }
        if let Some(c) = hexc(&u.skin) {
            k.skin = c;
        }
        if let Some(c) = hexc(&u.hair) {
            k.hair = c;
        }
        if k.style == Coat::Jacket && cx.era == ArtEra::Gunpowder {
            k.belts = Belts::Leather;
            k.pack = Some([0x3A, 0x34, 0x2E]);
        }
    }
    if k.hat == Hat::Bare && cx.era == ArtEra::Ancient {
        // Long-haired, moustached warriors.
        k.long_hair = true;
        k.beard = Some((k.hair, 0.0));
    }
    k
}

/// Places a group of figures on the base: back row first.
fn squad(cv: &mut Canvas, r: f32, fy: f32, kits: &[(Kit, Pose)]) {
    let slots: &[(f32, f32, f32)] = match kits.len() {
        1 => &[(0.0, 0.0, 1.0)],
        2 => &[(-0.2, -0.05, 0.97), (0.16, 0.03, 1.0)],
        _ => &[(-0.26, -0.075, 0.95), (0.23, -0.06, 0.95), (0.0, 0.035, 1.0)],
    };
    for (i, (k, pose)) in kits.iter().enumerate() {
        let (dx, dy, sc) = slots[i.min(slots.len() - 1)];
        person(cv, dx * r, fy + dy * r, 0.74 * r * sc, k, *pose);
    }
}

fn reins(cv: &mut Canvas, saddle: P, h: f32, hh: f32, hx: f32, fy: f32) {
    let hand = (saddle.0 + 0.22 * h, saddle.1 + (0.49 - 0.64) * h);
    let bit = (hx + 0.74 * hh, fy - 0.98 * hh);
    rod(cv, hand, bit, 0.012 * h, LEATHER);
}

fn mounted(cv: &mut Canvas, r: f32, fy: f32, k: &Kit, coat: C, cloth: Option<(C, C)>) {
    let (hx, hh, h) = (-0.05 * r, 0.6 * r, 0.7 * r);
    let saddle = horse(cv, hx, fy, hh, coat, cloth);
    person(cv, saddle.0, saddle.1 + 0.49 * h, h, k, Pose::Seated);
    let free_near = !matches!(k.arm, Arm::Bow | Arm::Rammer | Arm::Rifle | Arm::Blaster | Arm::Musket | Arm::Staff | Arm::Shovel | Arm::Blade(_)) && k.shield == Shield::None;
    if free_near {
        reins(cv, saddle, h, hh, hx, fy);
    }
}

fn howdah(cv: &mut Canvas, back: P, r: f32, k: &Kit, cx: &Ctx) {
    let (x, y) = back;
    poly(cv, &[(x - 0.26 * r, y + 0.02 * r), (x + 0.22 * r, y + 0.02 * r), (x + 0.2 * r, y + 0.2 * r), (x - 0.24 * r, y + 0.22 * r)], mix(cx.fac, WHITE, 0.1), 0.03 * r, 0.0);
    let mut crew = *k;
    crew.shield = Shield::None;
    crew.arm = Arm::Spear;
    crew.armour = None;
    crew.pack = None;
    person(cv, x - 0.04 * r, y + 0.16 * r, 0.5 * r, &crew, Pose::Stand);
    poly(cv, &[(x - 0.22 * r, y - 0.14 * r), (x + 0.18 * r, y - 0.14 * r), (x + 0.18 * r, y + 0.03 * r), (x - 0.22 * r, y + 0.03 * r)], WOOD, 0.03 * r, 0.0);
    for i in 0..4 {
        let xx = x - 0.18 * r + i as f32 * 0.11 * r;
        rod(cv, (xx, y - 0.14 * r), (xx, y + 0.02 * r), 0.015 * r, DARKWOOD);
    }
}

fn stand(cv: &mut Canvas, r: f32, fy: f32, ay: f32) {
    ellf(cv, 0.1 * r, fy - 0.01 * r, 0.32 * r, 0.05 * r, [0x00, 0x00, 0x00], 0.3);
    rod(cv, (0.0, fy - 0.02 * r), (0.0, ay + 0.04 * r), 0.03 * r, [0xB8, 0xC4, 0xC8]);
}

fn speeder(cv: &mut Canvas, r: f32, fy: f32, k: &Kit) {
    let y = fy - 0.32 * r;
    rod(cv, (0.0, fy - 0.02 * r), (0.0, y + 0.04 * r), 0.03 * r, [0xB8, 0xC4, 0xC8]);
    glow(cv, (-0.44 * r, y), (-0.46 * r, y), 0.06 * r, [0xFF, 0x9A, 0x4A]);
    poly(cv, &[(-0.42 * r, y - 0.06 * r), (0.1 * r, y - 0.1 * r), (0.2 * r, y), (-0.4 * r, y + 0.06 * r)], [0x8A, 0x86, 0x7A], 0.05 * r, 0.4);
    limb(cv, (0.1 * r, y - 0.07 * r), (0.55 * r, y - 0.09 * r), 0.02 * r, 0.015 * r, [0x6A, 0x6A, 0x66], 0.3);
    poly(cv, &[(0.46 * r, y - 0.16 * r), (0.6 * r, y - 0.14 * r), (0.6 * r, y - 0.04 * r), (0.46 * r, y - 0.02 * r)], [0x7A, 0x76, 0x6A], 0.02 * r, 0.3);
    let mut rk = *k;
    rk.arm = Arm::None;
    rk.pack = None;
    let h = 0.62 * r;
    person(cv, -0.12 * r, y - 0.07 * r + 0.49 * h, h, &rk, Pose::Seated);
}

fn model(cv: &mut Canvas, r: f32, fy: f32, ut: &UnitType, cx: &Ctx) {
    if let Some(fig) = &ut.figure {
        if iconic(cv, r, fy, fig, cx) {
            return;
        }
    }
    let era = cx.era;
    let k = base_kit(cx);
    let sprite = ut.sprite;
    use SpriteKind as K;
    match ut.class {
        UnitClass::Infantry | UnitClass::EliteInfantry | UnitClass::Skirmisher => {
            let pose = if matches!(era, ArtEra::Industrial | ArtEra::SciFi) { Pose::Advance } else { Pose::Stand };
            let mut k = k;
            match ut.class {
                UnitClass::Skirmisher => {
                    k.pack = None;
                    match era {
                        ArtEra::Ancient | ArtEra::Fantasy => {
                            k.armour = None;
                            k.shield = Shield::None;
                            k.arm = if sprite == Some(K::ArcherSkirmisher) || era == ArtEra::Fantasy { Arm::Bow } else { Arm::Spear };
                            if era == ArtEra::Fantasy {
                                k.hat = Hat::Hood;
                                k.hat_col = [0x4E, 0x5A, 0x3A];
                                k.cloak = Some([0x4E, 0x5A, 0x3A]);
                            } else {
                                k.hat = Hat::Bare;
                                k.long_hair = true;
                            }
                        }
                        ArtEra::Gunpowder => {
                            k.arm = Arm::Rifle;
                            k.belts = Belts::Leather;
                            k.trim = LEATHER;
                        }
                        _ => {}
                    }
                    let p2 = if era == ArtEra::Gunpowder { Pose::Advance } else { pose };
                    squad(cv, r, fy, &[(k, p2), (k, p2)]);
                }
                UnitClass::EliteInfantry => {
                    match era {
                        ArtEra::Gunpowder => {
                            if !matches!(cx.headgear(), Some("kepi") | Some("slouch_hat")) {
                                k.hat = Hat::Bearskin;
                            }
                            k.plume = Some([0xC0, 0x2A, 0x24]);
                        }
                        ArtEra::Ancient | ArtEra::Fantasy => {
                            k.cloak = Some(shade(k.coat, 0.8));
                            k.armour = Some([0x9A, 0x9C, 0x9E]);
                        }
                        _ => {}
                    }
                    let mut bearer = k;
                    bearer.arm = Arm::Banner(if matches!(era, ArtEra::Industrial | ArtEra::SciFi) { cx.team } else { shade(cx.fac, 1.25) });
                    bearer.shield = Shield::None;
                    bearer.pack = None;
                    squad(cv, r, fy, &[(bearer, Pose::Stand), (k, pose), (k, pose)]);
                }
                _ => {
                    if sprite == Some(K::MilitiaInfantry) {
                        k.pack = None;
                        k.style = Coat::Jacket;
                        k.belts = Belts::Leather;
                        k.trim = LEATHER;
                        if era == ArtEra::Gunpowder {
                            k.hat = Hat::Slouch;
                            k.hat_col = [0x5A, 0x4E, 0x3E];
                        }
                    }
                    let mut k3 = k;
                    if ut.is_engineer {
                        k3.arm = Arm::Shovel;
                        k3.pack = None;
                        k3.shield = Shield::None;
                    }
                    squad(cv, r, fy, &[(k, pose), (k, pose), (k3, if ut.is_engineer { Pose::Stand } else { pose })]);
                }
            }
        }
        UnitClass::Cavalry => {
            if era == ArtEra::SciFi {
                speeder(cv, r, fy, &k);
                return;
            }
            let mut k = k;
            k.pack = None;
            k.lower = Lower::Boots;
            k.boots = [0x22, 0x1E, 0x1C];
            if k.style == Coat::Tails {
                k.style = Coat::Jacket;
            }
            k.shield = if era == ArtEra::Ancient { Shield::Round } else { Shield::None };
            let lancer = sprite == Some(K::LancerCavalry);
            let heavy = sprite == Some(K::HeavyCavalry);
            k.arm = match era {
                ArtEra::Ancient | ArtEra::Fantasy => Arm::Spear,
                _ if lancer => Arm::Lance,
                _ => Arm::Sabre,
            };
            match era {
                ArtEra::Gunpowder => {
                    k.belts = Belts::Leather;
                    k.trim = WHITE;
                    if heavy {
                        k.hat = Hat::Cuirassier;
                        k.armour = Some(STEEL);
                        k.shiny_armour = true;
                        k.plume = Some([0xC0, 0x2A, 0x24]);
                    } else if lancer && cx.headgear() == Some("shako") {
                        k.hat = Hat::Czapka;
                        k.trim = [0xC8, 0x2A, 0x24];
                    }
                }
                ArtEra::Industrial => {
                    k.belts = Belts::Leather;
                    k.trim = [0x6A, 0x54, 0x3A];
                }
                ArtEra::Ancient => k.armour = None,
                _ => {}
            }
            let cloth = match era {
                ArtEra::Gunpowder | ArtEra::Industrial => Some((shade(k.coat, 0.8), k.trim)),
                ArtEra::Fantasy => Some((k.coat, k.trim)),
                _ => None,
            };
            mounted(cv, r, fy, &k, horse_coat(cx.seed), cloth);
        }
        UnitClass::Armor => match era {
            ArtEra::Ancient => {
                let back = elephant(cv, 0.0, fy, 0.66 * r, [0x7E, 0x7A, 0x74], 1);
                howdah(cv, back, r, &k, cx);
            }
            ArtEra::Fantasy => {
                let mut t = k;
                t.skin = [0x6E, 0x72, 0x60];
                t.coat = [0x5A, 0x4E, 0x3E];
                t.style = Coat::Tunic;
                t.armour = None;
                t.shield = Shield::None;
                t.hat = Hat::Bare;
                t.hair = [0x2A, 0x26, 0x22];
                t.lower = Lower::Bare;
                t.arm = Arm::Axe;
                person(cv, 0.0, fy, 1.15 * r, &t, Pose::Stand);
            }
            ArtEra::Gunpowder => {
                let mut k = k;
                k.hat = Hat::Cuirassier;
                k.armour = Some(STEEL);
                k.shiny_armour = true;
                k.arm = Arm::Sabre;
                k.pack = None;
                k.lower = Lower::Boots;
                k.style = Coat::Jacket;
                k.belts = Belts::Leather;
                k.trim = WHITE;
                mounted(cv, r, fy, &k, [0x32, 0x2A, 0x26], Some((shade(k.coat, 0.8), WHITE)));
            }
            ArtEra::SciFi => hover_tank(cv, r, fy, mix(cx.fac, [0xA0, 0xA6, 0xAE], 0.6)),
            ArtEra::Industrial => tank_model(cv, 0.0, fy, 0.92 * r, "rhomboid", mix(k.coat, [0x6A, 0x60, 0x44], 0.5)),
        },
        UnitClass::Artillery | UnitClass::AntiAir => {
            let aa = ut.class == UnitClass::AntiAir;
            let heavy = sprite == Some(K::HeavyRifledArtillery);
            if sprite == Some(K::Catapult) || matches!(era, ArtEra::Ancient | ArtEra::Fantasy) {
                gun_model(cv, 0.14 * r, fy, 0.85 * r, ArtEra::Ancient, false, k.coat, false);
            } else {
                gun_model(cv, 0.16 * r, fy, 0.85 * r, era, heavy, k.coat, aa);
            }
            let mut crew = k;
            crew.pack = None;
            crew.shield = Shield::None;
            crew.armour = if era == ArtEra::SciFi { crew.armour } else { None };
            crew.arm = if era == ArtEra::Gunpowder { Arm::Rammer } else { Arm::None };
            if crew.style == Coat::Tails {
                crew.style = Coat::Jacket;
            }
            let mut c2 = crew;
            c2.arm = Arm::None;
            person(cv, -0.52 * r, fy - 0.05 * r, 0.68 * r, &c2, Pose::Stand);
            person(cv, -0.3 * r, fy + 0.04 * r, 0.72 * r, &crew, Pose::Stand);
        }
        UnitClass::Naval => {
            let canvas_col = if cx.fac.iter().all(|&v| v < 0x50) { [0x3A, 0x36, 0x34] } else { [0xE6, 0xE0, 0xD0] };
            ship_model(cv, 0.0, fy - 0.02 * r, 0.95 * r, era, sprite, cx.fac, canvas_col);
        }
        UnitClass::AirFighter | UnitClass::AirBomber => {
            let bomber = ut.class == UnitClass::AirBomber;
            let ay = fy - 0.62 * r;
            stand(cv, r, fy, ay);
            match era {
                ArtEra::SciFi => spaceship(cv, 0.0, ay, 0.9 * r, sprite, ut.class, cx.team),
                ArtEra::Fantasy | ArtEra::Ancient => winged_beast(cv, 0.0, ay, 0.8 * r, if bomber { [0x3A, 0x36, 0x3A] } else { [0x6A, 0x4E, 0x32] }, !bomber),
                _ => aircraft(cv, 0.0, ay, 0.85 * r, mix(k.coat, [0xB8, 0xA8, 0x80], 0.45), cx.team, "biplane", bomber),
            }
        }
        UnitClass::Fortification => fortification(cv, r, fy, era, &k, sprite),
        UnitClass::Transport => match era {
            ArtEra::Industrial => truck(cv, 0.0, fy, 0.9 * r, mix(k.coat, [0x5A, 0x5E, 0x4A], 0.5), sprite == Some(K::HalftrackTransport)),
            ArtEra::SciFi => hover_tank(cv, r, fy, [0x9A, 0xA0, 0xA8]),
            _ => {
                wagon(cv, -0.22 * r, fy, 0.9 * r);
                horse(cv, 0.4 * r, fy + 0.02 * r, 0.42 * r, horse_coat(cx.seed), None);
            }
        },
    }
}

// ------------------------------------------------------------------ iconic figures

fn iconic(cv: &mut Canvas, r: f32, fy: f32, fig: &FigureDef, cx: &Ctx) -> bool {
    let main = |d: C| hexc(&fig.main).unwrap_or(d);
    let trim = |d: C| hexc(&fig.trim).unwrap_or(d);
    let accent = |d: C| hexc(&fig.accent).unwrap_or(d);
    let hair = |d: C| hexc(&fig.hair).unwrap_or(d);
    let h = 0.78 * r;
    match fig.kind.as_str() {
        "wizard" => {
            let grey = main([0x8E, 0x8E, 0x94]);
            let mut k = Kit::new(grey, grey);
            k.style = Coat::Robe;
            k.hat = Hat::Wizard;
            k.hat_col = trim(shade(grey, 0.9));
            k.beard = Some((hair([0xE4, 0xE2, 0xDE]), 0.16));
            k.hair = hair([0xE4, 0xE2, 0xDE]);
            k.long_hair = true;
            k.cloak = Some(shade(grey, 0.85));
            k.arm = Arm::Staff;
            k.trim = [0x6A, 0x5A, 0x48];
            person(cv, 0.0, fy, h * 1.05, &k, Pose::Stand);
        }
        "wraith" => {
            let b = main([0x14, 0x14, 0x18]);
            let mut k = Kit::new(b, b);
            k.style = Coat::Robe;
            k.void_face = true;
            k.cloak = Some(shade(b, 1.3));
            k.arm = Arm::Sword;
            k.skin = [0x3A, 0x3C, 0x42];
            person(cv, 0.0, fy, h * 1.1, &k, Pose::Stand);
        }
        "robed_knight" => {
            let tunic = trim([0xD6, 0xC6, 0xA4]);
            let mut k = Kit::new(tunic, shade(tunic, 0.9));
            k.style = Coat::Tunic;
            k.lower = Lower::Boots;
            k.boots = [0x3A, 0x2C, 0x22];
            k.cloak = Some(main([0x6A, 0x46, 0x2C]));
            k.hair = hair([0xA8, 0x5E, 0x30]);
            k.beard = Some((hair([0xA8, 0x5E, 0x30]), 0.03));
            k.belts = Belts::Leather;
            k.trim = [0x5A, 0x40, 0x2A];
            k.arm = Arm::Blade(accent([0x6F, 0xB8, 0xFF]));
            person(cv, 0.0, fy, h, &k, Pose::Stand);
        }
        "dark_knight" => {
            let b = main([0x16, 0x16, 0x1A]);
            let mut k = Kit::new(b, b);
            k.cloak = Some(shade(b, 1.5));
            k.hat = Hat::Masked;
            k.hat_col = b;
            k.lower = Lower::Boots;
            k.boots = b;
            k.style = Coat::Greatcoat;
            k.skin = shade(b, 1.4);
            k.belts = Belts::Leather;
            k.trim = [0x5A, 0x5C, 0x64];
            k.arm = Arm::Blade(accent([0xFF, 0x3A, 0x30]));
            let hh = h * 1.12;
            person(cv, 0.0, fy, hh, &k, Pose::Stand);
            let p = |dx: f32, up: f32| (dx * hh, fy - up * hh);
            poly(cv, &[p(0.0, 0.72), p(0.06, 0.72), p(0.06, 0.66), p(0.0, 0.66)], [0x3A, 0x3C, 0x44], 0.005 * hh, 0.5);
            for (i, c) in [[0xE0, 0x3A, 0x30], [0x4A, 0xC0, 0x5A], [0x6F, 0xB8, 0xFF]].into_iter().enumerate() {
                let l = p(0.012 + i as f32 * 0.018, 0.69);
                ellf(cv, l.0, l.1, 0.006 * hh, 0.006 * hh, c, 1.0);
            }
        }
        "trooper_t" | "trooper_lens" | "rebel" => {
            let armour = main([0xEC, 0xEC, 0xE8]);
            let mut k = Kit::new(armour, armour);
            k.lower = Lower::Boots;
            k.boots = armour;
            k.armour = Some(armour);
            k.shiny_armour = true;
            k.arm = Arm::Blaster;
            k.hat_col = armour;
            k.skin = [0x2A, 0x2C, 0x30];
            match fig.kind.as_str() {
                "trooper_t" => {
                    k.hat = Hat::TVisor;
                    k.belts = Belts::Webbing;
                    k.trim = trim([0x3F, 0x7F, 0xD6]);
                }
                "trooper_lens" => {
                    k.hat = Hat::Lenses;
                    k.belts = Belts::Webbing;
                    k.trim = [0xD8, 0xD8, 0xD4];
                }
                _ => {
                    k = Kit::new(trim([0xC8, 0xB8, 0x90]), [0x4A, 0x4A, 0x44]);
                    k.lower = Lower::Boots;
                    k.hat = Hat::SteelBrim;
                    k.hat_col = [0xD0, 0xC8, 0xB0];
                    k.belts = Belts::Leather;
                    k.trim = [0x3A, 0x2E, 0x24];
                    k.arm = Arm::Blaster;
                    k.pack = Some([0x6A, 0x62, 0x4A]);
                }
            }
            squad(cv, r, fy, &[(k, Pose::Advance), (k, Pose::Advance), (k, Pose::Advance)]);
        }
        "droid_thin" => {
            let c = main([0xC8, 0xB8, 0x8E]);
            for (dx, dy, sc) in [(-0.26f32, -0.075f32, 0.95f32), (0.23, -0.06, 0.95), (0.0, 0.035, 1.0)] {
                b1(cv, dx * r, fy + dy * r, 0.8 * r * sc, c);
            }
        }
        "droid_heavy" => {
            let c = main([0x6E, 0x7E, 0x94]);
            for (dx, dy, sc) in [(-0.22f32, -0.06f32, 0.95f32), (0.18, 0.03, 1.0)] {
                b2(cv, dx * r, fy + dy * r, 0.78 * r * sc, c);
            }
        }
        "cyborg" => {
            let bone = main([0xE6, 0xE0, 0xD0]);
            let mut k = Kit::new(bone, shade(bone, 0.9));
            k.lower = Lower::Boots;
            k.boots = [0x5A, 0x5C, 0x60];
            k.cloak = Some(trim([0x4A, 0x55, 0x66]));
            k.armour = Some(bone);
            k.shiny_armour = true;
            k.hat = Hat::SciHelm;
            k.hat_col = bone;
            k.arm = Arm::Blade(accent([0x4C, 0xC0, 0x5A]));
            let hh = h * 1.12;
            let p = |dx: f32, up: f32| (dx * hh, fy - up * hh);
            limb(cv, p(-0.05, 0.75), p(-0.2, 0.86), 0.022 * hh, 0.018 * hh, shade(bone, 0.7), 0.2);
            glow(cv, p(-0.2, 0.86), p(-0.32, 1.18), 0.025 * hh, [0x6F, 0xB8, 0xFF]);
            person(cv, 0.0, fy, hh, &k, Pose::Stand);
            limb(cv, p(0.06, 0.72), p(0.24, 0.8), 0.022 * hh, 0.018 * hh, bone, 0.2);
            glow(cv, p(0.24, 0.8), p(0.44, 1.02), 0.025 * hh, [0xFF, 0x9A, 0x30]);
            let eye = p(0.05, 0.91);
            ellf(cv, eye.0, eye.1, 0.012 * hh, 0.01 * hh, [0xE0, 0xC0, 0x30], 1.0);
        }
        "elf_archer" | "ranger" => {
            let mut k = Kit::new(trim([0x7E, 0x92, 0x6A]), [0x5A, 0x58, 0x44]);
            k.lower = Lower::Boots;
            k.boots = [0x4A, 0x3C, 0x2C];
            k.style = Coat::Tunic;
            k.cloak = Some(main([0x5A, 0x6E, 0x4A]));
            k.arm = Arm::Bow;
            k.trim = [0x8A, 0x7A, 0x52];
            if fig.kind == "elf_archer" {
                k.hair = hair([0xE8, 0xD0, 0x80]);
                k.long_hair = true;
                k.coat = trim([0x9A, 0xA8, 0x82]);
            } else {
                k.hat = Hat::Hood;
                k.hat_col = main([0x4E, 0x5A, 0x3A]);
                k.beard = Some(([0x3A, 0x2C, 0x22], 0.02));
            }
            squad(cv, r, fy, &[(k, Pose::Stand), (k, Pose::Stand)]);
        }
        "dwarf" => {
            let mut k = Kit::new(main([0x7A, 0x5E, 0x44]), [0x5A, 0x48, 0x36]);
            k.lower = Lower::Boots;
            k.boots = [0x3A, 0x2C, 0x22];
            k.style = Coat::Tunic;
            k.armour = Some([0x8A, 0x8E, 0x92]);
            k.hat = Hat::Dome;
            k.hat_col = STEEL;
            k.beard = Some((hair([0xA8, 0x52, 0x26]), 0.2));
            k.arm = Arm::Axe;
            k.shield = Shield::Round;
            k.shield_col = [0x6A, 0x5A, 0x4A];
            for (dx, dy, sc) in [(-0.26f32, -0.075f32, 0.95f32), (0.23, -0.06, 0.95), (0.0, 0.035, 1.0)] {
                person(cv, dx * r, fy + dy * r, 0.56 * r * sc, &k, Pose::Stand);
            }
        }
        "orc" | "brute" => {
            let brute = fig.kind == "brute";
            let mut k = Kit::new(trim(if brute { [0x22, 0x20, 0x24] } else { [0x4A, 0x3E, 0x30] }), [0x2E, 0x2A, 0x26]);
            k.skin = main(if brute { [0x5A, 0x50, 0x48] } else { [0x6E, 0x78, 0x4E] });
            k.lower = Lower::Boots;
            k.boots = [0x2A, 0x24, 0x20];
            k.style = Coat::Tunic;
            k.armour = Some([0x4E, 0x4A, 0x46]);
            k.hat = if brute { Hat::Dome } else { Hat::Conical };
            k.hat_col = [0x3E, 0x3A, 0x36];
            k.arm = if brute { Arm::Pike } else { Arm::Sword };
            k.trim = [0x4A, 0x3A, 0x2A];
            if brute {
                k.shield = Shield::Round;
                k.shield_col = [0x1E, 0x1C, 0x20];
            }
            let sc = if brute { 1.02 } else { 0.86 };
            for (dx, dy, s2) in [(-0.26f32, -0.075f32, 0.95f32), (0.23, -0.06, 0.95), (0.0, 0.035, 1.0)] {
                let hh = 0.76 * r * sc * s2;
                person(cv, dx * r, fy + dy * r, hh, &k, Pose::Stand);
                if brute {
                    // White hand on the shield.
                    let (sx, sy) = (dx * r + 0.09 * hh, fy + dy * r - 0.6 * hh);
                    ellf(cv, sx, sy + 0.02 * hh, 0.04 * hh, 0.035 * hh, [0xEC, 0xEA, 0xE4], 1.0);
                    for f in 0..4 {
                        rod(cv, (sx - 0.03 * hh + f as f32 * 0.02 * hh, sy), (sx - 0.04 * hh + f as f32 * 0.027 * hh, sy - 0.07 * hh), 0.012 * hh, [0xEC, 0xEA, 0xE4]);
                    }
                }
            }
        }
        "winged_guard" => {
            let b = main([0x1E, 0x1E, 0x24]);
            let mut k = Kit::new(b, [0x3A, 0x3A, 0x40]);
            k.lower = Lower::Boots;
            k.style = Coat::Tunic;
            k.hat = Hat::Winged;
            k.arm = Arm::Spear;
            k.trim = trim([0xC0, 0xC6, 0xCE]);
            k.emblem = true;
            k.shield = Shield::Kite;
            k.shield_col = b;
            k.cloak = Some(shade(b, 1.2));
            squad(cv, r, fy, &[(k, Pose::Stand), (k, Pose::Stand), (k, Pose::Stand)]);
        }
        "horse_rider" | "wolf_rider" => {
            let mut k = Kit::new([0x6E, 0x62, 0x4A], [0x4A, 0x40, 0x34]);
            k.lower = Lower::Boots;
            k.boots = [0x3A, 0x2C, 0x22];
            k.style = Coat::Tunic;
            if fig.kind == "wolf_rider" {
                k.skin = trim([0x6E, 0x78, 0x4E]);
                k.coat = [0x4A, 0x3E, 0x30];
                k.hat = Hat::Conical;
                k.hat_col = [0x3E, 0x3A, 0x36];
                k.arm = Arm::Sword;
                let h = 0.66 * r;
                let saddle = warg(cv, -0.05 * r, fy, 0.56 * r, main([0x6E, 0x6A, 0x62]));
                person(cv, saddle.0, saddle.1 + 0.49 * h, h, &k, Pose::Seated);
            } else {
                k.cloak = Some(main([0x3E, 0x5E, 0x36]));
                k.armour = Some([0x8A, 0x8E, 0x92]);
                k.hat = Hat::Pot;
                k.hat_col = [0xA8, 0xAC, 0xB2];
                k.plume = Some([0xD8, 0xCC, 0xA8]);
                k.arm = Arm::Spear;
                k.shield = Shield::Round;
                k.shield_col = main([0x3E, 0x5E, 0x36]);
                k.hair = [0xC8, 0xA8, 0x60];
                k.long_hair = true;
                mounted(cv, r, fy, &k, hair(horse_coat(cx.seed)), Some((main([0x3E, 0x5E, 0x36]), GOLD)));
            }
        }
        "war_beast" => {
            let back = elephant(cv, -0.02 * r, fy, 0.8 * r, main([0x7A, 0x76, 0x70]), 2);
            let mut kk = base_kit(cx);
            kk.coat = trim([0x8A, 0x2E, 0x26]);
            kk.skin = [0x8A, 0x5E, 0x3E];
            kk.shield = Shield::None;
            howdah(cv, back, r * 0.9, &kk, cx);
        }
        "dark_tower" => {
            let st = main([0x20, 0x1E, 0x22]);
            let q = |dx: f32, up: f32| (dx * r, fy - up * r);
            poly(cv, &[q(-0.3, 0.0), q(0.3, 0.0), q(0.16, 0.86), q(-0.16, 0.86)], st, 0.08 * r, 0.3);
            for s in [-1.0f32, 1.0] {
                poly(cv, &[q(s * 0.16, 0.86), q(s * 0.24, 1.08), q(s * 0.1, 0.92)], shade(st, 1.4), 0.02 * r, 0.4);
            }
            let eye = q(0.0, 0.96);
            glow(cv, eye, (eye.0 + 0.01, eye.1), 0.12 * r, accent([0xF2, 0x7A, 0x22]));
            ellf(cv, eye.0, eye.1, 0.11 * r, 0.05 * r, [0xFF, 0xC0, 0x40], 1.0);
            rod(cv, q(0.0, 1.0), q(0.0, 0.92), 0.025 * r, [0x10, 0x08, 0x04]);
            for i in 0..5 {
                let w = q(0.0, 0.15 + i as f32 * 0.14);
                ellf(cv, w.0, w.1, 0.02 * r, 0.025 * r, [0xC8, 0x5A, 0x20], 0.8);
            }
        }
        "walker_quad" => walker(cv, r, fy, main([0xA8, 0xAC, 0xB2]), 4, None),
        "walker_six" => walker(cv, r, fy, main([0xB8, 0xB0, 0x9C]), 6, Some(trim([0x3F, 0x7F, 0xD6]))),
        "walker_biped" => {
            let c = main([0xA8, 0xAC, 0xB2]);
            let q = |dx: f32, up: f32| (dx * r, fy - up * r);
            for (s, f) in [(-1.0f32, 0.7f32), (1.0, 1.0)] {
                let c2 = shade(c, f);
                limb(cv, q(s * 0.08, 0.62), q(s * 0.2, 0.36), 0.04 * r, 0.035 * r, c2, 0.3);
                limb(cv, q(s * 0.2, 0.36), q(s * 0.1, 0.06), 0.035 * r, 0.03 * r, c2, 0.3);
                poly(cv, &[q(s * 0.1 - 0.1, 0.06), q(s * 0.1 + 0.1, 0.06), q(s * 0.1 + 0.12, 0.0), q(s * 0.1 - 0.12, 0.0)], c2, 0.02 * r, 0.3);
            }
            poly(cv, &[q(-0.22, 0.98), q(0.24, 0.96), q(0.34, 0.8), q(0.22, 0.64), q(-0.2, 0.64)], c, 0.08 * r, 0.5);
            polyf(cv, &[q(0.12, 0.86), q(0.3, 0.84), q(0.3, 0.8), q(0.12, 0.82)], BLACK, 1.0);
            limb(cv, q(0.2, 0.7), q(0.42, 0.7), 0.025 * r, 0.02 * r, shade(c, 0.6), 0.3);
        }
        "hover_wedge" => hover_tank(cv, r, fy, main([0xA8, 0xAC, 0xB2])),
        "fighter_hex" | "fighter_x" | "droid_fighter" => {
            let ay = fy - 0.62 * r;
            stand(cv, r, fy, ay);
            let q = |dx: f32, up: f32| (dx * r, ay - up * r);
            match fig.kind.as_str() {
                "fighter_hex" => {
                    let c = main([0xA8, 0xAE, 0xB8]);
                    let wing = |cv: &mut Canvas, wx: f32, f: f32| {
                        let pts: Vec<P> = (0..6)
                            .map(|i| {
                                let a = i as f32 * std::f32::consts::FRAC_PI_3 + std::f32::consts::FRAC_PI_6;
                                (wx + a.cos() * 0.11 * r, ay + a.sin() * 0.36 * r)
                            })
                            .collect();
                        poly(cv, &pts, shade([0x34, 0x38, 0x42], f), 0.04 * r, 0.4);
                        for k in 0..3 {
                            let up = if k % 2 == 0 { -0.3 } else { 0.3 };
                            rod(cv, (wx, ay), (wx + (k as f32 - 1.0) * 0.06 * r, ay + up * r), 0.006 * r, [0x22, 0x24, 0x2A]);
                        }
                    };
                    wing(cv, -0.3 * r, 0.7);
                    limb(cv, q(-0.3, 0.0), q(0.34, 0.0), 0.035 * r, 0.035 * r, c, 0.4);
                    ell(cv, 0.0, ay, 0.14 * r, 0.14 * r, c, 0.6);
                    ellf(cv, 0.03 * r, ay, 0.07 * r, 0.07 * r, [0x1E, 0x22, 0x2A], 1.0);
                    for k in 0..8 {
                        let a = k as f32 * 0.785;
                        rod(cv, (0.03 * r, ay), (0.03 * r + a.cos() * 0.06 * r, ay + a.sin() * 0.06 * r), 0.006 * r, c);
                    }
                    wing(cv, 0.34 * r, 1.0);
                }
                "fighter_x" => {
                    let white = main([0xE2, 0xE0, 0xDA]);
                    let stripe = trim([0xC8, 0x4A, 0x3A]);
                    let wing = |cv: &mut Canvas, up: f32, f: f32| {
                        poly(cv, &[q(-0.22, 0.0), q(0.0, 0.0), q(-0.12, up), q(-0.3, up)], shade(white, f), 0.02 * r, 0.3);
                        rod(cv, q(-0.25, up * 0.7), q(-0.14, up * 0.7), 0.025 * r, stripe);
                        limb(cv, q(-0.36, up * 1.02), q(0.22, up * 1.02), 0.012 * r, 0.01 * r, [0x6A, 0x6E, 0x74], 0.3);
                    };
                    wing(cv, 0.3, 0.75);
                    limb(cv, q(-0.3, 0.06), q(-0.04, 0.06), 0.045 * r, 0.04 * r, shade(white, 0.9), 0.3);
                    poly(cv, &[q(-0.44, 0.06), q(0.3, 0.02), q(0.58, 0.0), q(0.3, -0.04), q(-0.44, -0.06)], white, 0.04 * r, 0.4);
                    rod(cv, q(0.1, 0.0), q(0.3, -0.01), 0.02 * r, stripe);
                    let cp = q(0.0, 0.04);
                    ellf(cv, cp.0, cp.1, 0.07 * r, 0.025 * r, [0x2A, 0x3A, 0x4A], 1.0);
                    wing(cv, -0.32, 1.0);
                }
                _ => {
                    let c = main([0x8A, 0x60, 0x48]);
                    for (s, f) in [(1.0f32, 0.7f32), (-1.0, 1.0)] {
                        poly(cv, &[q(0.08, 0.0), q(-0.5, s * 0.3), q(-0.4, s * 0.06), q(-0.2, s * 0.02)], shade(c, f), 0.03 * r, 0.3);
                        limb(cv, q(-0.4, s * 0.25), q(0.2, s * 0.25), 0.012 * r, 0.01 * r, shade(c, 0.6 * f), 0.3);
                    }
                    let hd = q(0.12, 0.0);
                    ell(cv, hd.0, hd.1, 0.12 * r, 0.07 * r, shade(c, 1.15), 0.4);
                    let eye = q(0.2, 0.0);
                    ellf(cv, eye.0, eye.1, 0.025 * r, 0.025 * r, [0xD8, 0xC8, 0x60], 1.0);
                }
            }
        }
        "wedge_ship" | "sphere_station" | "ring_ship" => {
            let c = main([0xB8, 0xBC, 0xC4]);
            let ay = fy - 0.5 * r;
            stand(cv, r, fy, ay);
            let q = |dx: f32, up: f32| (dx * r, ay - up * r);
            match fig.kind.as_str() {
                "wedge_ship" => {
                    poly(cv, &[q(0.78, 0.0), q(-0.58, 0.26), q(-0.6, -0.2)], c, 0.2 * r, 0.4);
                    rod(cv, q(0.7, 0.0), q(-0.56, 0.02), 0.012 * r, shade(c, 0.7));
                    if fig.trim.is_some() {
                        rod(cv, q(0.45, 0.04), q(-0.3, 0.17), 0.035 * r, trim([0xC8, 0x3A, 0x30]));
                    }
                    poly(cv, &[q(-0.5, 0.1), q(-0.3, 0.1), q(-0.32, 0.3), q(-0.46, 0.3)], shade(c, 1.05), 0.03 * r, 0.4);
                    poly(cv, &[q(-0.56, 0.3), q(-0.22, 0.3), q(-0.24, 0.36), q(-0.54, 0.36)], shade(c, 1.1), 0.02 * r, 0.4);
                    for up in [-0.1f32, 0.02, 0.14] {
                        glow(cv, q(-0.62, up), q(-0.64, up), 0.05 * r, [0x8A, 0xC8, 0xFF]);
                    }
                }
                "sphere_station" => {
                    ell(cv, 0.0, ay, 0.45 * r, 0.45 * r, c, 0.4);
                    rod(cv, q(-0.45, 0.02), q(0.45, 0.02), 0.025 * r, shade(c, 0.55));
                    let dish = q(0.16, 0.2);
                    ell(cv, dish.0, dish.1, 0.1 * r, 0.1 * r, shade(c, 0.75), 0.0);
                    ellf(cv, dish.0, dish.1, 0.03 * r, 0.03 * r, accent([0x6F, 0xE0, 0x6A]), 1.0);
                    for i in 0..30 {
                        let (dx, dy) = ((h01(i, 1, 21) - 0.5) * 0.8, (h01(i, 2, 21) - 0.5) * 0.8);
                        if dx * dx + dy * dy < 0.16 {
                            ellf(cv, dx * r, ay + dy * r, 0.012 * r, 0.006 * r, shade(c, 0.75), 0.8);
                        }
                    }
                }
                _ => {
                    ell(cv, 0.0, ay, 0.62 * r, 0.26 * r, shade(c, 0.9), 0.3);
                    ellf(cv, 0.0, ay, 0.38 * r, 0.13 * r, [0x04, 0x06, 0x0C], 1.0);
                    ell(cv, 0.0, ay, 0.17 * r, 0.17 * r, c, 0.4);
                }
            }
        }
        "tank_box" | "tank_turret_light" | "tank_cab" => {
            let body = mix(base_kit(cx).coat, [0x6A, 0x60, 0x44], 0.5);
            tank_model(cv, 0.0, fy, 0.92 * r, fig.kind.as_str(), body);
        }
        "airship" | "monoplane" => {
            let ay = fy - 0.62 * r;
            stand(cv, r, fy, ay);
            let body = mix(base_kit(cx).coat, [0xB8, 0xA8, 0x80], 0.45);
            aircraft(cv, 0.0, ay, 0.85 * r, body, cx.team, fig.kind.as_str(), false);
        }
        _ => return false,
    }
    true
}

fn b1(cv: &mut Canvas, x: f32, fy: f32, h: f32, c: C) {
    let p = |dx: f32, up: f32| (x + dx * h, fy - up * h);
    let far = shade(c, 0.7);
    limb(cv, p(-0.02, 0.5), p(-0.05, 0.27), 0.018 * h, 0.016 * h, far, 0.2);
    limb(cv, p(-0.05, 0.27), p(-0.06, 0.03), 0.016 * h, 0.014 * h, far, 0.2);
    limb(cv, p(0.02, 0.5), p(0.06, 0.27), 0.018 * h, 0.016 * h, c, 0.2);
    limb(cv, p(0.06, 0.27), p(0.08, 0.03), 0.016 * h, 0.014 * h, c, 0.2);
    for (a, f) in [(p(-0.07, 0.03), far), (p(0.1, 0.03), c)] {
        ell(cv, a.0, a.1, 0.04 * h, 0.014 * h, f, 0.2);
    }
    limb(cv, p(0.0, 0.5), p(0.0, 0.58), 0.022 * h, 0.022 * h, c, 0.2);
    poly(cv, &[p(-0.06, 0.82), p(0.06, 0.82), p(0.05, 0.58), p(-0.04, 0.58)], c, 0.03 * h, 0.3);
    poly(cv, &[p(-0.12, 0.8), p(-0.06, 0.8), p(-0.06, 0.62), p(-0.11, 0.64)], shade(c, 0.85), 0.02 * h, 0.2);
    limb(cv, p(0.0, 0.82), p(0.0, 0.9), 0.01 * h, 0.01 * h, c, 0.2);
    limb(cv, p(-0.03, 0.92), p(0.12, 0.89), 0.035 * h, 0.02 * h, c, 0.3);
    limb(cv, p(0.04, 0.8), p(0.1, 0.68), 0.012 * h, 0.012 * h, c, 0.2);
    limb(cv, p(0.1, 0.68), p(0.2, 0.74), 0.012 * h, 0.012 * h, c, 0.2);
    limb(cv, p(0.08, 0.7), p(0.3, 0.8), 0.018 * h, 0.015 * h, [0x2A, 0x2C, 0x30], 0.4);
}

fn b2(cv: &mut Canvas, x: f32, fy: f32, h: f32, c: C) {
    let p = |dx: f32, up: f32| (x + dx * h, fy - up * h);
    let far = shade(c, 0.72);
    limb(cv, p(-0.04, 0.42), p(-0.06, 0.04), 0.045 * h, 0.035 * h, far, 0.4);
    limb(cv, p(-0.18, 0.74), p(-0.16, 0.45), 0.05 * h, 0.05 * h, far, 0.4);
    limb(cv, p(0.05, 0.42), p(0.08, 0.04), 0.045 * h, 0.035 * h, c, 0.4);
    for a in [p(-0.06, 0.03), p(0.09, 0.03)] {
        ell(cv, a.0 + 0.02 * h, a.1, 0.06 * h, 0.022 * h, shade(c, 0.8), 0.3);
    }
    poly(cv, &[p(-0.2, 0.82), p(0.2, 0.82), p(0.14, 0.44), p(-0.12, 0.44)], c, 0.08 * h, 0.5);
    let hd = p(0.0, 0.86);
    ell(cv, hd.0, hd.1, 0.04 * h, 0.035 * h, c, 0.4);
    limb(cv, p(0.18, 0.76), p(0.2, 0.48), 0.055 * h, 0.06 * h, shade(c, 0.9), 0.4);
    rod(cv, p(0.2, 0.5), p(0.3, 0.5), 0.03 * h, [0x2A, 0x2C, 0x30]);
}

fn walker(cv: &mut Canvas, r: f32, fy: f32, c: C, legs: usize, stripe: Option<C>) {
    let q = |dx: f32, up: f32| (dx * r, fy - up * r);
    let xs: Vec<f32> = if legs == 6 { vec![-0.42, -0.24, -0.06, 0.08, 0.26, 0.44] } else { vec![-0.36, -0.2, 0.14, 0.3] };
    let body_up = if legs == 6 { 0.4 } else { 0.62 };
    for (i, &lx) in xs.iter().enumerate() {
        let c2 = shade(c, if i % 2 == 0 { 0.7 } else { 1.0 });
        let knee = q(lx + if legs == 6 { 0.06 } else { 0.0 }, body_up * 0.55);
        limb(cv, q(lx, body_up), knee, 0.035 * r, 0.03 * r, c2, 0.3);
        limb(cv, knee, q(lx, 0.04), 0.03 * r, 0.028 * r, c2, 0.3);
        let foot = q(lx, 0.03);
        ell(cv, foot.0, foot.1, 0.06 * r, 0.025 * r, shade(c2, 0.85), 0.3);
    }
    if legs == 6 {
        poly(cv, &[q(-0.56, body_up + 0.24), q(0.5, body_up + 0.24), q(0.62, body_up + 0.1), q(0.5, body_up - 0.04), q(-0.56, body_up - 0.04)], c, 0.08 * r, 0.4);
        if let Some(s) = stripe {
            rod(cv, q(-0.54, body_up + 0.1), q(0.5, body_up + 0.1), 0.03 * r, s);
        }
        limb(cv, q(0.0, body_up + 0.26), q(0.22, body_up + 0.34), 0.05 * r, 0.03 * r, shade(c, 0.9), 0.4);
    } else {
        poly(cv, &[q(-0.46, body_up + 0.32), q(0.36, body_up + 0.32), q(0.4, body_up + 0.02), q(-0.48, body_up)], c, 0.1 * r, 0.4);
        for i in 0..3 {
            let xx = -0.42 + i as f32 * 0.28;
            rod(cv, q(xx, body_up + 0.02), q(xx, body_up + 0.3), 0.008 * r, shade(c, 0.7));
        }
        limb(cv, q(0.36, body_up + 0.18), q(0.48, body_up + 0.18), 0.05 * r, 0.05 * r, shade(c, 0.8), 0.3);
        poly(cv, &[q(0.46, body_up + 0.3), q(0.7, body_up + 0.26), q(0.72, body_up + 0.08), q(0.46, body_up + 0.06)], shade(c, 1.05), 0.05 * r, 0.4);
        polyf(cv, &[q(0.6, body_up + 0.22), q(0.7, body_up + 0.21), q(0.7, body_up + 0.18), q(0.6, body_up + 0.19)], BLACK, 1.0);
        rod(cv, q(0.66, body_up + 0.1), q(0.82, body_up + 0.1), 0.014 * r, [0x3A, 0x3C, 0x42]);
    }
}

// ------------------------------------------------------------------ the miniature

#[derive(Hash, PartialEq, Eq, Clone)]
struct Key {
    camp: String,
    unit: String,
    own: bool,
    grey: bool,
    r: i32,
    era: u8,
    space: bool,
}

type SpriteCache = Mutex<HashMap<Key, Arc<Sprite>>>;

fn cache() -> &'static SpriteCache {
    static CACHE: OnceLock<SpriteCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn era_code(e: ArtEra) -> u8 {
    match e {
        ArtEra::Ancient => 0,
        ArtEra::Gunpowder => 1,
        ArtEra::Industrial => 2,
        ArtEra::SciFi => 3,
        ArtEra::Fantasy => 4,
    }
}

fn render_sprite(r: f32, ut: &UnitType, cx: &Ctx, space: bool, grey: bool) -> Sprite {
    let (x0, y0) = ((-1.25 * r).floor(), (-1.45 * r).floor());
    let (w, h) = ((2.5 * r).ceil() as usize + 2, (2.25 * r).ceil() as usize + 2);
    let mut cv = Canvas::new(x0, y0, w, h);
    // Base: cast shadow, painted edge in the side's colour, flocked (or water) top.
    let (by, rx, ry, depth) = (0.42 * r, 0.66 * r, 0.215 * r, 0.065 * r);
    ellf(&mut cv, 0.06 * r, by + 0.08 * r, rx * 1.02, ry * 1.12, [0, 0, 0], 0.42);
    let team = cx.team;
    cv.fill((-rx, by - ry, rx, by + ry + depth), |x, y| {
        let dx = x / rx;
        if dx.abs() > 1.0 {
            return None;
        }
        let half = ry * (1.0 - dx * dx).sqrt();
        if y < by || y > by + depth + half {
            return None;
        }
        Some((lit(team, dx, 0.0, (1.0 - dx * dx).sqrt(), 0.3), 1.0))
    });
    let naval = ut.class == UnitClass::Naval && !space;
    cv.fill((-rx, by - ry, rx, by + ry), |x, y| {
        let (dx, dy) = (x / rx, (y - by) / ry);
        let d2 = dx * dx + dy * dy;
        if d2 > 1.0 {
            return None;
        }
        if d2 > 0.86 {
            return Some((shade(team, 1.15), 1.0));
        }
        let n = h01((x * 3.0) as i32, (y * 3.0) as i32, 3);
        let c = if space {
            if n > 0.985 {
                [0xC8, 0xD0, 0xE0]
            } else {
                [0x12, 0x16, 0x1E]
            }
        } else if naval {
            let wave = ((x * 0.5 + y * 1.6) * 0.9).sin() * 0.06;
            shade([0x2E, 0x5A, 0x6A], 0.95 + wave + n * 0.08)
        } else {
            shade(mix([0x4E, 0x5A, 0x32], [0x6A, 0x62, 0x40], h01((x * 0.5) as i32, (y * 0.8) as i32, 8)), 0.85 + n * 0.3)
        };
        Some((c, 1.0))
    });
    let fy = by + 0.02 * r;
    let model_from = by - ry;
    if space {
        let done = ut.figure.as_ref().is_some_and(|f| iconic(&mut cv, r, fy, f, cx));
        if !done {
            let ay = fy - 0.55 * r;
            stand(&mut cv, r, fy, ay);
            spaceship(&mut cv, 0.0, ay, 0.9 * r, ut.sprite, ut.class, team);
        }
    } else {
        model(&mut cv, r, fy, ut, cx);
    }
    cv.outline(model_from, 0.45);
    cv.into_sprite(grey.then_some(model_from))
}

/// A painted miniature on a round base for `unit`, standing in the hex centred at (cx, cy).
pub(super) fn draw_miniature(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, unit: &Unit, game: &GameState, other_layer: bool) {
    let ut = game.unit_type(&unit.type_id);
    let eff = game.unit_effective_type(unit);
    let own = unit.side == Side::Player;
    let grey = own && !game.unit_can_act(unit);
    let meta = &game.campaign.meta;
    let faction = if own { &meta.player_faction } else { &meta.enemy_faction };
    let team = if own { [0x3A, 0x6E, 0xA8] } else { [0xB0, 0x40, 0x34] };
    let era = meta.art_era_for(&game.scenario);
    let space = game.active_theme() == CampaignTheme::Space;
    let key = Key { camp: meta.id.clone(), unit: eff.id.clone(), own, grey, r: (r * 4.0).round() as i32, era: era_code(era), space };
    let hit = cache().lock().ok().and_then(|c| c.get(&key).cloned());
    let sprite = match hit {
        Some(s) => s,
        None => {
            let ctx = Ctx { era, fac: faction_colour(&faction.color), team, uniform: faction.uniform.as_ref(), seed: &eff.id };
            let s = Arc::new(render_sprite(r, eff, &ctx, space, grey));
            if let Ok(mut c) = cache().lock() {
                if c.len() > 1500 {
                    c.clear();
                }
                c.insert(key, s.clone());
            }
            s
        }
    };
    sprite.blit(img, cx, cy);

    let (x, y) = (cx as f32, cy as f32);
    let (bx, by, brx, bry) = (x, y + r * 0.42, r * 0.66, r * 0.215);
    // Strength plate (front left of the base), rank and readiness.
    let sc = if r >= 40.0 { 2 } else { 1 };
    let s_txt = unit.strength.to_string();
    let tw = s_txt.chars().count() as i32 * 4 * sc - sc;
    let (pw, ph) = (tw + 4 * sc, 5 * sc + 3 * sc);
    let (plx, ply) = ((bx - brx * 0.98) as i32, (by + bry * 0.15) as i32);
    rect(img, plx + 1, ply + 1, pw, ph, [0x00, 0x00, 0x00], 0.5);
    rect(img, plx, ply, pw, ph, [0x1E, 0x20, 0x22], 1.0);
    rect(img, plx, ply, pw, 1, [0x5A, 0x5E, 0x62], 1.0);
    draw_text(img, plx + 2 * sc, ply + (ph - 5 * sc) / 2, &s_txt, sc, if own && unit.is_core { GOLD } else { [0xEE, 0xEC, 0xE4] });
    for k in 0..unit.stars() {
        star(img, plx + k * 6, ply - 6, 1);
    }
    if own {
        let (can_move, can_attack) = game.unit_action_flags(unit);
        let flags = [(can_move, if ut.has_recon_move() { GOLD } else { [0x6E, 0xC8, 0x6A] }), (can_attack, [0xE0, 0x56, 0x48])];
        for (i, (on, c)) in flags.into_iter().enumerate() {
            let (gx, gy) = (bx + brx * 0.8, by + bry * (-0.1 + i as f32 * 0.75));
            let rr = (r * 0.05).max(2.0);
            disc(img, gx, gy, rr + 0.8, [0x10, 0x10, 0x12], 1.0);
            disc(img, gx, gy, rr, if on { c } else { [0x3A, 0x3A, 0x3C] }, 1.0);
            if on {
                disc(img, gx - rr * 0.3, gy - rr * 0.3, rr * 0.35, mix(c, [0xFF, 0xFF, 0xFF], 0.6), 1.0);
            }
        }
    }
    if ut.aura_bonus > 0 || game.aura_bonus_for(unit.id) > 0 {
        let rr = (r * if ut.aura_bonus > 0 { 0.06 } else { 0.04 }).max(2.0);
        disc(img, bx - brx * 0.62, by - bry * 1.5, rr + 0.8, [0x10, 0x10, 0x12], 1.0);
        disc(img, bx - brx * 0.62, by - bry * 1.5, rr, GOLD, 1.0);
    }
    if other_layer {
        let (ax, ay) = (bx + brx * 0.95, by - bry * 1.6);
        polygon(img, &[(ax, ay - r * 0.08), (ax + r * 0.07, ay + r * 0.04), (ax - r * 0.07, ay + r * 0.04)], GOLD, 1.0);
    }
}
