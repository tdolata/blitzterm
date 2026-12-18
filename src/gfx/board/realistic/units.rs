//! Painted miniatures on round bases for the realistic set: true-to-life proportions, volume
//! shading (spheres for heads and domes, cylinders for limbs and barrels, gradient slabs for bodies
//! and hulls), era-appropriate kit and uniforms in the faction's colour.

use super::super::prim::*;
use super::{sphere, LIGHT};
use crate::data::{ArtEra, CampaignTheme, FigureDef, UnitClass, UnitType};
use crate::game::{GameState, Side, Unit};
use image::RgbaImage;

const SKIN: C = [0xD8, 0xA8, 0x84];
const WOOD: C = [0x7A, 0x56, 0x34];
const STEEL: C = [0xA8, 0xAE, 0xB4];
const DARK: C = [0x22, 0x22, 0x24];
const GOLD: C = [0xD8, 0xB2, 0x4A];

// ------------------------------------------------------------------ shaded shapes

fn unit_light() -> (f32, f32, f32) {
    let n = (LIGHT.0 * LIGHT.0 + LIGHT.1 * LIGHT.1 + LIGHT.2 * LIGHT.2).sqrt();
    (LIGHT.0 / n, LIGHT.1 / n, LIGHT.2 / n)
}

/// Cylinder from a to b with diameter w, shaded across its width.
fn cyl(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), w: f32, base: C) {
    let l = unit_light();
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let len = (vx * vx + vy * vy).sqrt().max(0.001);
    let (px, py) = (-vy / len, vx / len);
    let half = (w / 2.0).max(0.6);
    let (x0, x1) = (
        (a.0.min(b.0) - half).floor() as i32,
        (a.0.max(b.0) + half).ceil() as i32,
    );
    let (y0, y1) = (
        (a.1.min(b.1) - half).floor() as i32,
        (a.1.max(b.1) + half).ceil() as i32,
    );
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (qx, qy) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let along = (qx * vx + qy * vy) / (len * len);
            if !(-0.02..=1.02).contains(&along) {
                continue;
            }
            let across = qx * px + qy * py;
            let t = across / half;
            if t.abs() > 1.0 {
                continue;
            }
            let nz = (1.0 - t * t).sqrt();
            let lam = (px * t * l.0 + py * t * l.1 + nz * l.2).max(0.0);
            blend(img, x, y, shade(base, 0.45 + 0.75 * lam), 1.0);
        }
    }
}

/// Polygon with a top-to-bottom light falloff and a lit left edge (bodies, hulls, sails).
fn slab(img: &mut RgbaImage, pts: &[(f32, f32)], base: C) {
    if pts.len() < 3 {
        return;
    }
    let y0 = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
    let y1 = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
    let x0 = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min);
    let x1 = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max);
    let n = pts.len();
    for y in y0.floor() as i32..=y1.ceil() as i32 {
        let py = y as f32 + 0.5;
        for x in x0.floor() as i32..=x1.ceil() as i32 {
            let px = x as f32 + 0.5;
            let mut inside = false;
            for i in 0..n {
                let (xi, yi) = pts[i];
                let (xj, yj) = pts[(i + n - 1) % n];
                if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
                    inside = !inside;
                }
            }
            if inside {
                let ty = ((py - y0) / (y1 - y0).max(1.0)).clamp(0.0, 1.0);
                let tx = ((px - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0);
                blend(img, x, y, shade(base, 1.18 - 0.38 * ty - 0.12 * tx), 1.0);
            }
        }
    }
}

fn quad(x: f32, y: f32, w: f32, h: f32) -> [(f32, f32); 4] {
    [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}

fn energy(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), w: f32, c: C) {
    stroke(img, a, b, w * 2.6, c, 0.3);
    stroke(img, a, b, w * 1.4, c, 0.9);
    stroke(img, a, b, (w * 0.6).max(1.0), [0xFF, 0xFF, 0xFF], 1.0);
}

fn hexc(v: &Option<String>, d: C) -> C {
    v.as_deref()
        .and_then(|s| u32::from_str_radix(s.trim_start_matches('#'), 16).ok())
        .map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
        .unwrap_or(d)
}

// ------------------------------------------------------------------ people

#[derive(Clone, Copy, PartialEq)]
enum Helm {
    None,
    Bronze,
    Shako,
    Bearskin,
    Steel,
    Cap,
    Armour,
    Hood,
    Conical,
    Wizard,
    Winged,
    Horned,
    TVisor,
    Lenses,
    Masked,
}

#[derive(Clone, Copy, PartialEq)]
enum Arm {
    None,
    Spear,
    Musket,
    Rifle,
    Blaster,
    Sword,
    Bow,
    Staff,
    Axe,
    Shovel,
    Blade(C),
}

#[derive(Clone, Copy)]
struct Kit {
    coat: C,
    legs: C,
    skin: C,
    helm: Helm,
    helm_col: C,
    arm: Arm,
    cloak: Option<C>,
    robe: Option<C>,
    beard: Option<C>,
    hair: Option<C>,
    shield: Option<C>,
    void_face: bool,
    marking: Option<C>,
}

impl Kit {
    fn new(coat: C, legs: C) -> Kit {
        Kit {
            coat,
            legs,
            skin: SKIN,
            helm: Helm::None,
            helm_col: coat,
            arm: Arm::None,
            cloak: None,
            robe: None,
            beard: None,
            hair: None,
            shield: None,
            void_face: false,
            marking: None,
        }
    }
}

/// A standing figure with feet at (x, fy) and height h.
fn person(img: &mut RgbaImage, x: f32, fy: f32, h: f32, k: &Kit) {
    let head = (x, fy - h * 0.9);
    let hr = h * 0.075;
    let sh = fy - h * 0.8;
    let waist = fy - h * 0.47;
    if let Some(c) = k.cloak {
        slab(
            img,
            &[
                (x - h * 0.13, sh),
                (x + h * 0.13, sh),
                (x + h * 0.2, fy - h * 0.12),
                (x - h * 0.2, fy - h * 0.12),
            ],
            shade(c, 0.85),
        );
    }
    if let Some(c) = k.hair {
        slab(
            img,
            &[
                (x - hr * 1.0, head.1),
                (x + hr * 1.0, head.1),
                (x + hr * 0.9, sh + h * 0.08),
                (x - hr * 0.9, sh + h * 0.08),
            ],
            c,
        );
    }
    match k.robe {
        Some(c) => slab(
            img,
            &[
                (x - h * 0.12, sh),
                (x + h * 0.12, sh),
                (x + h * 0.17, fy),
                (x - h * 0.17, fy),
            ],
            c,
        ),
        None => {
            cyl(
                img,
                (x - h * 0.05, waist),
                (x - h * 0.055, fy - h * 0.04),
                h * 0.085,
                k.legs,
            );
            cyl(
                img,
                (x + h * 0.05, waist),
                (x + h * 0.055, fy - h * 0.04),
                h * 0.085,
                k.legs,
            );
            rect(
                img,
                (x - h * 0.1) as i32,
                (fy - h * 0.05) as i32,
                (h * 0.08).max(1.0) as i32,
                (h * 0.05).max(1.0) as i32,
                DARK,
                1.0,
            );
            rect(
                img,
                (x + h * 0.02) as i32,
                (fy - h * 0.05) as i32,
                (h * 0.08).max(1.0) as i32,
                (h * 0.05).max(1.0) as i32,
                DARK,
                1.0,
            );
        }
    }
    slab(
        img,
        &[
            (x - h * 0.12, sh),
            (x + h * 0.12, sh),
            (x + h * 0.095, waist),
            (x - h * 0.095, waist),
        ],
        k.coat,
    );
    if let Some(m) = k.marking {
        rect(
            img,
            (x - h * 0.11) as i32,
            sh as i32,
            (h * 0.22) as i32,
            (h * 0.04).max(1.0) as i32,
            m,
            1.0,
        );
    }
    rect(
        img,
        (x - h * 0.095) as i32,
        (waist - h * 0.04) as i32,
        (h * 0.19) as i32,
        (h * 0.035).max(1.0) as i32,
        shade(k.coat, 0.55),
        1.0,
    );
    // Arms and hands.
    let hand_r = (x + h * 0.16, fy - h * 0.52);
    let hand_l = (x - h * 0.15, fy - h * 0.52);
    cyl(img, (x + h * 0.11, sh + h * 0.03), hand_r, h * 0.07, k.coat);
    cyl(img, (x - h * 0.11, sh + h * 0.03), hand_l, h * 0.07, k.coat);
    // Weapon in the right hand.
    match k.arm {
        Arm::Spear => {
            cyl(
                img,
                (hand_r.0, fy - h * 0.02),
                (hand_r.0 + h * 0.02, fy - h * 1.22),
                (h * 0.03).max(1.0),
                WOOD,
            );
            polygon(
                img,
                &[
                    (hand_r.0 + h * 0.02, fy - h * 1.32),
                    (hand_r.0 + h * 0.05, fy - h * 1.2),
                    (hand_r.0 - h * 0.01, fy - h * 1.2),
                ],
                STEEL,
                1.0,
            );
        }
        Arm::Musket | Arm::Rifle => {
            cyl(
                img,
                (hand_r.0 - h * 0.02, fy - h * 0.35),
                (hand_r.0 + h * 0.04, fy - h * 1.08),
                (h * 0.04).max(1.0),
                WOOD,
            );
            stroke(
                img,
                (hand_r.0 + h * 0.04, fy - h * 1.05),
                (hand_r.0 + h * 0.045, fy - h * 1.12),
                1.0,
                STEEL,
                1.0,
            );
            if k.arm == Arm::Musket {
                stroke(
                    img,
                    (hand_r.0 + h * 0.045, fy - h * 1.1),
                    (hand_r.0 + h * 0.05, fy - h * 1.24),
                    1.0,
                    STEEL,
                    1.0,
                );
            }
        }
        Arm::Blaster => {
            slab(
                img,
                &quad(hand_r.0 - h * 0.03, hand_r.1 - h * 0.06, h * 0.2, h * 0.06),
                DARK,
            );
        }
        Arm::Sword => cyl(
            img,
            hand_r,
            (hand_r.0 + h * 0.08, hand_r.1 - h * 0.34),
            (h * 0.035).max(1.0),
            STEEL,
        ),
        Arm::Bow => {
            for i in 0..10 {
                let a0 = -1.25 + i as f32 * 0.25;
                let p = |a: f32| {
                    (
                        hand_l.0 - h * 0.08 + a.cos() * h * 0.08,
                        hand_l.1 + a.sin() * h * 0.3,
                    )
                };
                stroke(img, p(a0), p(a0 + 0.25), (h * 0.025).max(1.0), WOOD, 1.0);
            }
        }
        Arm::Staff => {
            cyl(
                img,
                (hand_r.0, fy),
                (hand_r.0 + h * 0.03, fy - h * 1.12),
                (h * 0.04).max(1.0),
                WOOD,
            );
            sphere(
                img,
                hand_r.0 + h * 0.03,
                fy - h * 1.14,
                h * 0.035,
                [0x9A, 0x7A, 0x52],
                0.2,
            );
        }
        Arm::Axe => {
            cyl(
                img,
                (hand_r.0, fy - h * 0.1),
                (hand_r.0 + h * 0.03, fy - h * 0.8),
                (h * 0.035).max(1.0),
                WOOD,
            );
            polygon(
                img,
                &[
                    (hand_r.0 + h * 0.03, fy - h * 0.8),
                    (hand_r.0 + h * 0.15, fy - h * 0.86),
                    (hand_r.0 + h * 0.15, fy - h * 0.66),
                    (hand_r.0 + h * 0.03, fy - h * 0.7),
                ],
                STEEL,
                1.0,
            );
        }
        Arm::Shovel => {
            cyl(
                img,
                (hand_r.0, fy - h * 0.1),
                (hand_r.0 + h * 0.02, fy - h * 0.85),
                (h * 0.03).max(1.0),
                WOOD,
            );
            ellipse(img, hand_r.0, fy - h * 0.08, h * 0.04, h * 0.06, STEEL, 1.0);
        }
        Arm::Blade(c) => energy(
            img,
            (hand_r.0, hand_r.1),
            (hand_r.0 + h * 0.15, hand_r.1 - h * 0.55),
            (h * 0.025).max(1.0),
            c,
        ),
        Arm::None => {}
    }
    sphere(img, hand_r.0, hand_r.1, h * 0.035, k.skin, 0.0);
    sphere(img, hand_l.0, hand_l.1, h * 0.035, k.skin, 0.0);
    if let Some(c) = k.shield {
        slab(
            img,
            &[
                (x - h * 0.24, fy - h * 0.72),
                (x - h * 0.08, fy - h * 0.72),
                (x - h * 0.08, fy - h * 0.32),
                (x - h * 0.24, fy - h * 0.32),
            ],
            c,
        );
        sphere(img, x - h * 0.16, fy - h * 0.52, h * 0.025, GOLD, 0.6);
    }
    // Head.
    if k.void_face {
        sphere(img, head.0, head.1, hr * 1.4, k.coat, 0.0);
        ellipse(
            img,
            head.0,
            head.1 + hr * 0.2,
            hr * 0.7,
            hr * 0.9,
            [0x04, 0x04, 0x06],
            1.0,
        );
        return;
    }
    sphere(img, head.0, head.1, hr, k.skin, 0.1);
    if let Some(c) = k.beard {
        let long = k.helm == Helm::Wizard || k.helm == Helm::Horned;
        polygon(
            img,
            &[
                (head.0 - hr, head.1 + hr * 0.1),
                (head.0 + hr, head.1 + hr * 0.1),
                (head.0, head.1 + hr * if long { 3.2 } else { 1.5 }),
            ],
            c,
            1.0,
        );
    }
    if let Some(c) = k.hair {
        polygon(
            img,
            &[
                (head.0 - hr * 1.05, head.1),
                (head.0 - hr * 0.6, head.1 - hr * 1.0),
                (head.0 + hr * 0.6, head.1 - hr * 1.0),
                (head.0 + hr * 1.05, head.1),
            ],
            c,
            1.0,
        );
    }
    let hc = k.helm_col;
    match k.helm {
        Helm::None => {}
        Helm::Bronze => {
            sphere(
                img,
                head.0,
                head.1 - hr * 0.3,
                hr * 1.05,
                [0xB0, 0x8A, 0x3E],
                0.6,
            );
            rect(
                img,
                (head.0 - hr * 0.3) as i32,
                (head.1 - hr * 2.0) as i32,
                (hr * 0.6).max(1.0) as i32,
                (hr * 0.8) as i32,
                [0xA0, 0x2E, 0x26],
                1.0,
            );
        }
        Helm::Shako | Helm::Bearskin => {
            let (hh, c) = if k.helm == Helm::Bearskin {
                (hr * 3.0, [0x1E, 0x1A, 0x18])
            } else {
                (hr * 1.9, [0x24, 0x26, 0x2C])
            };
            slab(
                img,
                &[
                    (head.0 - hr * 0.95, head.1 - hr * 0.5 - hh),
                    (head.0 + hr * 0.95, head.1 - hr * 0.5 - hh),
                    (head.0 + hr, head.1 - hr * 0.4),
                    (head.0 - hr, head.1 - hr * 0.4),
                ],
                c,
            );
            if k.helm == Helm::Shako {
                rect(
                    img,
                    (head.0 - hr * 0.2) as i32,
                    (head.1 - hr * 0.5 - hh - hr * 0.6) as i32,
                    (hr * 0.4).max(1.0) as i32,
                    (hr * 0.7) as i32,
                    [0xE8, 0xE4, 0xDA],
                    1.0,
                );
            }
        }
        Helm::Steel => {
            ellipse(
                img,
                head.0,
                head.1 - hr * 0.3,
                hr * 1.5,
                hr * 0.4,
                shade(hc, 0.85),
                1.0,
            );
            sphere(img, head.0, head.1 - hr * 0.45, hr * 1.0, hc, 0.25);
        }
        Helm::Cap => sphere(img, head.0, head.1 - hr * 0.55, hr * 0.9, hc, 0.05),
        Helm::Armour | Helm::TVisor | Helm::Lenses | Helm::Masked => {
            sphere(img, head.0, head.1 - hr * 0.1, hr * 1.3, hc, 0.7);
            match k.helm {
                Helm::TVisor => {
                    rect(
                        img,
                        (head.0 - hr * 0.8) as i32,
                        (head.1 - hr * 0.2) as i32,
                        (hr * 1.6) as i32,
                        (hr * 0.35).max(1.0) as i32,
                        DARK,
                        1.0,
                    );
                    rect(
                        img,
                        (head.0 - hr * 0.18) as i32,
                        (head.1 - hr * 0.2) as i32,
                        (hr * 0.36).max(1.0) as i32,
                        (hr * 1.0) as i32,
                        DARK,
                        1.0,
                    );
                    if let Some(m) = k.marking {
                        rect(
                            img,
                            (head.0 - hr * 1.0) as i32,
                            (head.1 - hr * 0.95) as i32,
                            (hr * 2.0) as i32,
                            (hr * 0.25).max(1.0) as i32,
                            m,
                            1.0,
                        );
                    }
                }
                Helm::Lenses => {
                    ellipse(
                        img,
                        head.0 - hr * 0.45,
                        head.1 - hr * 0.15,
                        hr * 0.38,
                        hr * 0.32,
                        DARK,
                        1.0,
                    );
                    ellipse(
                        img,
                        head.0 + hr * 0.45,
                        head.1 - hr * 0.15,
                        hr * 0.38,
                        hr * 0.32,
                        DARK,
                        1.0,
                    );
                    stroke(
                        img,
                        (head.0 - hr * 0.35, head.1 + hr * 0.65),
                        (head.0 + hr * 0.35, head.1 + hr * 0.65),
                        1.0,
                        [0x5A, 0x5A, 0x60],
                        1.0,
                    );
                }
                Helm::Masked => {
                    polygon(
                        img,
                        &[
                            (head.0 - hr * 1.4, head.1 + hr * 0.2),
                            (head.0 + hr * 1.4, head.1 + hr * 0.2),
                            (head.0 + hr * 1.6, head.1 + hr * 1.3),
                            (head.0 - hr * 1.6, head.1 + hr * 1.3),
                        ],
                        shade(hc, 1.2),
                        1.0,
                    );
                    ellipse(
                        img,
                        head.0 - hr * 0.45,
                        head.1 - hr * 0.05,
                        hr * 0.32,
                        hr * 0.25,
                        [0x3A, 0x3A, 0x44],
                        1.0,
                    );
                    ellipse(
                        img,
                        head.0 + hr * 0.45,
                        head.1 - hr * 0.05,
                        hr * 0.32,
                        hr * 0.25,
                        [0x3A, 0x3A, 0x44],
                        1.0,
                    );
                    polygon(
                        img,
                        &[
                            (head.0 - hr * 0.3, head.1 + hr * 0.35),
                            (head.0 + hr * 0.3, head.1 + hr * 0.35),
                            (head.0, head.1 + hr * 0.95),
                        ],
                        [0x6A, 0x6A, 0x74],
                        1.0,
                    );
                }
                _ => rect(
                    img,
                    (head.0 - hr * 0.8) as i32,
                    (head.1 - hr * 0.15) as i32,
                    (hr * 1.6) as i32,
                    (hr * 0.4).max(1.0) as i32,
                    [0x3A, 0x4E, 0x6A],
                    1.0,
                ),
            }
        }
        Helm::Hood => {
            sphere(img, head.0, head.1 - hr * 0.1, hr * 1.35, hc, 0.0);
            ellipse(
                img,
                head.0,
                head.1 + hr * 0.15,
                hr * 0.75,
                hr * 0.85,
                k.skin,
                1.0,
            );
        }
        Helm::Conical => {
            sphere(img, head.0, head.1 - hr * 0.35, hr * 1.02, STEEL, 0.5);
            polygon(
                img,
                &[
                    (head.0 - hr * 0.9, head.1 - hr * 0.6),
                    (head.0 + hr * 0.9, head.1 - hr * 0.6),
                    (head.0, head.1 - hr * 2.0),
                ],
                shade(STEEL, 1.1),
                1.0,
            );
        }
        Helm::Wizard => {
            ellipse(
                img,
                head.0,
                head.1 - hr * 0.75,
                hr * 2.2,
                hr * 0.45,
                shade(hc, 0.8),
                1.0,
            );
            slab(
                img,
                &[
                    (head.0 - hr * 0.9, head.1 - hr * 0.8),
                    (head.0 + hr * 0.9, head.1 - hr * 0.8),
                    (head.0 + hr * 0.6, head.1 - hr * 3.4),
                    (head.0 + hr * 0.2, head.1 - hr * 3.3),
                ],
                hc,
            );
        }
        Helm::Winged => {
            sphere(
                img,
                head.0,
                head.1 - hr * 0.4,
                hr * 1.1,
                [0xD0, 0xD4, 0xDA],
                0.7,
            );
            for s in [-1.0f32, 1.0] {
                polygon(
                    img,
                    &[
                        (head.0 + s * hr, head.1 - hr * 0.6),
                        (head.0 + s * hr * 2.0, head.1 - hr * 2.0),
                        (head.0 + s * hr * 1.2, head.1 - hr * 1.2),
                    ],
                    [0xF0, 0xF0, 0xEC],
                    1.0,
                );
            }
        }
        Helm::Horned => {
            sphere(img, head.0, head.1 - hr * 0.4, hr * 1.05, STEEL, 0.5);
            for s in [-1.0f32, 1.0] {
                polygon(
                    img,
                    &[
                        (head.0 + s * hr * 0.8, head.1 - hr * 0.7),
                        (head.0 + s * hr * 1.7, head.1 - hr * 1.7),
                        (head.0 + s * hr * 0.6, head.1 - hr * 1.1),
                    ],
                    [0xE8, 0xE0, 0xC8],
                    1.0,
                );
            }
        }
    }
}

// ------------------------------------------------------------------ machines and animals

fn horse(img: &mut RgbaImage, x: f32, fy: f32, h: f32, coat: C) {
    for (lx, front) in [(-0.32f32, false), (-0.22, false), (0.2, true), (0.3, true)] {
        let knee = (
            x + lx * h + if front { h * 0.02 } else { -h * 0.02 },
            fy - h * 0.17,
        );
        cyl(
            img,
            (x + lx * h, fy - h * 0.34),
            knee,
            h * 0.07,
            shade(coat, 0.9),
        );
        cyl(
            img,
            knee,
            (x + lx * h, fy - h * 0.01),
            h * 0.05,
            shade(coat, 0.85),
        );
    }
    slab(
        img,
        &[
            (x - h * 0.4, fy - h * 0.52),
            (x + h * 0.36, fy - h * 0.52),
            (x + h * 0.4, fy - h * 0.3),
            (x - h * 0.4, fy - h * 0.3),
        ],
        coat,
    );
    sphere(img, x - h * 0.36, fy - h * 0.42, h * 0.11, coat, 0.1);
    sphere(img, x + h * 0.33, fy - h * 0.42, h * 0.11, coat, 0.1);
    cyl(
        img,
        (x + h * 0.36, fy - h * 0.48),
        (x + h * 0.5, fy - h * 0.72),
        h * 0.12,
        coat,
    );
    cyl(
        img,
        (x + h * 0.5, fy - h * 0.72),
        (x + h * 0.66, fy - h * 0.62),
        h * 0.09,
        coat,
    );
    cyl(
        img,
        (x - h * 0.44, fy - h * 0.48),
        (x - h * 0.56, fy - h * 0.26),
        h * 0.05,
        shade(coat, 0.5),
    );
    stroke(
        img,
        (x + h * 0.46, fy - h * 0.78),
        (x + h * 0.38, fy - h * 0.55),
        (h * 0.04).max(1.0),
        shade(coat, 0.45),
        1.0,
    );
}

fn wheel(img: &mut RgbaImage, x: f32, y: f32, rr: f32) {
    disc(img, x, y, rr, shade(WOOD, 0.7), 1.0);
    disc(img, x, y, rr * 0.78, shade(WOOD, 1.1), 1.0);
    for k in 0..6 {
        let a = k as f32 * 1.047;
        stroke(
            img,
            (x, y),
            (x + a.cos() * rr * 0.75, y + a.sin() * rr * 0.75),
            1.0,
            shade(WOOD, 0.7),
            1.0,
        );
    }
    sphere(img, x, y, rr * 0.2, STEEL, 0.4);
}

fn tank(img: &mut RgbaImage, x: f32, fy: f32, s: f32, body: C, era: ArtEra) {
    if era == ArtEra::SciFi {
        ellipse(
            img,
            x,
            fy - s * 0.04,
            s * 0.5,
            s * 0.05,
            [0x8A, 0xD8, 0xFF],
            0.7,
        );
        slab(
            img,
            &[
                (x - s * 0.5, fy - s * 0.12),
                (x + s * 0.55, fy - s * 0.18),
                (x + s * 0.5, fy - s * 0.34),
                (x - s * 0.42, fy - s * 0.36),
            ],
            body,
        );
        sphere(img, x - s * 0.05, fy - s * 0.4, s * 0.13, body, 0.4);
        cyl(
            img,
            (x + s * 0.05, fy - s * 0.42),
            (x + s * 0.62, fy - s * 0.48),
            s * 0.05,
            shade(body, 0.8),
        );
        return;
    }
    // Track run with road wheels, hull, turret and gun.
    slab(
        img,
        &[
            (x - s * 0.55, fy - s * 0.26),
            (x + s * 0.55, fy - s * 0.26),
            (x + s * 0.48, fy),
            (x - s * 0.48, fy),
        ],
        [0x3A, 0x38, 0x32],
    );
    for i in 0..6 {
        sphere(
            img,
            x - s * 0.4 + i as f32 * s * 0.16,
            fy - s * 0.1,
            s * 0.06,
            [0x5A, 0x58, 0x52],
            0.1,
        );
    }
    slab(
        img,
        &[
            (x - s * 0.5, fy - s * 0.44),
            (x + s * 0.5, fy - s * 0.44),
            (x + s * 0.55, fy - s * 0.24),
            (x - s * 0.52, fy - s * 0.24),
        ],
        body,
    );
    slab(
        img,
        &[
            (x - s * 0.22, fy - s * 0.6),
            (x + s * 0.14, fy - s * 0.6),
            (x + s * 0.2, fy - s * 0.44),
            (x - s * 0.26, fy - s * 0.44),
        ],
        shade(body, 1.05),
    );
    cyl(
        img,
        (x + s * 0.12, fy - s * 0.54),
        (x + s * 0.66, fy - s * 0.56),
        s * 0.055,
        shade(body, 0.85),
    );
}

fn gun(img: &mut RgbaImage, x: f32, fy: f32, s: f32, era: ArtEra, up: bool) {
    let barrel = match era {
        ArtEra::Gunpowder => [0x3A, 0x3A, 0x3E],
        ArtEra::Industrial => [0x5A, 0x60, 0x4A],
        _ => [0x8A, 0x8E, 0x96],
    };
    match era {
        ArtEra::Ancient | ArtEra::Fantasy => {
            slab(
                img,
                &quad(x - s * 0.4, fy - s * 0.22, s * 0.8, s * 0.1),
                WOOD,
            );
            wheel(img, x - s * 0.28, fy - s * 0.08, s * 0.09);
            wheel(img, x + s * 0.28, fy - s * 0.08, s * 0.09);
            let tip = if up {
                (x + s * 0.2, fy - s * 0.95)
            } else {
                (x + s * 0.35, fy - s * 0.82)
            };
            cyl(img, (x - s * 0.1, fy - s * 0.22), tip, s * 0.06, WOOD);
            sphere(img, tip.0, tip.1, s * 0.08, [0x8E, 0x8A, 0x82], 0.2);
        }
        ArtEra::SciFi => {
            slab(
                img,
                &quad(x - s * 0.3, fy - s * 0.24, s * 0.6, s * 0.24),
                [0x7A, 0x80, 0x8A],
            );
            sphere(img, x, fy - s * 0.36, s * 0.16, [0xB0, 0xB6, 0xBE], 0.5);
            let tip = if up {
                (x + s * 0.18, fy - s * 0.95)
            } else {
                (x + s * 0.62, fy - s * 0.46)
            };
            cyl(img, (x, fy - s * 0.38), tip, s * 0.07, [0x6A, 0x70, 0x7A]);
        }
        _ => {
            let tip = if up {
                (x + s * 0.22, fy - s * 0.95)
            } else {
                (x + s * 0.62, fy - s * 0.42)
            };
            cyl(
                img,
                (x - s * 0.15, fy - s * 0.12),
                (x - s * 0.55, fy - s * 0.02),
                s * 0.06,
                WOOD,
            );
            cyl(img, (x - s * 0.2, fy - s * 0.3), tip, s * 0.13, barrel);
            if era == ArtEra::Industrial {
                slab(
                    img,
                    &quad(x - s * 0.08, fy - s * 0.5, s * 0.1, s * 0.34),
                    shade(barrel, 1.1),
                );
            }
            wheel(img, x - s * 0.08, fy - s * 0.16, s * 0.17);
        }
    }
}

fn ship(img: &mut RgbaImage, x: f32, fy: f32, s: f32, era: ArtEra, flag: C, carrier: bool) {
    ellipse(
        img,
        x - s * 0.05,
        fy - s * 0.02,
        s * 0.7,
        s * 0.07,
        [0xE8, 0xF0, 0xF2],
        0.6,
    );
    let hull = if era == ArtEra::Industrial {
        [0x6E, 0x74, 0x7A]
    } else {
        [0x6A, 0x4A, 0x30]
    };
    slab(
        img,
        &[
            (x - s * 0.6, fy - s * 0.18),
            (x + s * 0.68, fy - s * 0.2),
            (x + s * 0.5, fy),
            (x - s * 0.5, fy),
        ],
        hull,
    );
    rect(
        img,
        (x - s * 0.58) as i32,
        (fy - s * 0.2) as i32,
        (s * 1.24) as i32,
        (s * 0.03).max(1.0) as i32,
        shade(hull, 1.3),
        1.0,
    );
    if carrier {
        slab(
            img,
            &quad(x - s * 0.66, fy - s * 0.27, s * 1.32, s * 0.07),
            [0x5A, 0x5E, 0x62],
        );
        slab(
            img,
            &quad(x + s * 0.2, fy - s * 0.42, s * 0.12, s * 0.15),
            [0x7A, 0x7E, 0x84],
        );
        return;
    }
    match era {
        ArtEra::Industrial => {
            slab(
                img,
                &quad(x - s * 0.25, fy - s * 0.38, s * 0.45, s * 0.18),
                [0x8A, 0x90, 0x96],
            );
            for k in 0..2 {
                cyl(
                    img,
                    (x - s * 0.1 + k as f32 * s * 0.16, fy - s * 0.38),
                    (x - s * 0.1 + k as f32 * s * 0.16, fy - s * 0.6),
                    s * 0.08,
                    [0x4A, 0x4E, 0x52],
                );
            }
            sphere(
                img,
                x + s * 0.42,
                fy - s * 0.26,
                s * 0.07,
                [0x7A, 0x80, 0x86],
                0.4,
            );
            cyl(
                img,
                (x + s * 0.42, fy - s * 0.27),
                (x + s * 0.65, fy - s * 0.3),
                s * 0.03,
                DARK,
            );
            disc(
                img,
                x + s * 0.05,
                fy - s * 0.72,
                s * 0.07,
                [0xB0, 0xB0, 0xB0],
                0.5,
            );
        }
        ArtEra::Ancient => {
            for k in 0..7 {
                let ox = x - s * 0.42 + k as f32 * s * 0.13;
                stroke(
                    img,
                    (ox, fy - s * 0.06),
                    (ox - s * 0.07, fy + s * 0.08),
                    1.0,
                    [0xA8, 0x86, 0x5A],
                    1.0,
                );
            }
            cyl(img, (x, fy - s * 0.18), (x, fy - s * 0.9), s * 0.035, WOOD);
            slab(
                img,
                &quad(x - s * 0.3, fy - s * 0.85, s * 0.6, s * 0.48),
                [0xE0, 0xD6, 0xBE],
            );
            rect(
                img,
                (x - s * 0.3) as i32,
                (fy - s * 0.68) as i32,
                (s * 0.6) as i32,
                (s * 0.08).max(1.0) as i32,
                flag,
                1.0,
            );
        }
        _ => {
            for (mx, top) in [(-0.22f32, 0.95f32), (0.14, 1.05), (0.42, 0.8)] {
                cyl(
                    img,
                    (x + mx * s, fy - s * 0.18),
                    (x + mx * s, fy - s * top),
                    s * 0.03,
                    WOOD,
                );
                slab(
                    img,
                    &quad(
                        x + mx * s - s * 0.13,
                        fy - s * top + s * 0.08,
                        s * 0.26,
                        s * (top - 0.4) * 0.55,
                    ),
                    [0xE8, 0xE2, 0xD2],
                );
                slab(
                    img,
                    &quad(
                        x + mx * s - s * 0.11,
                        fy - s * top + s * 0.08 + s * (top - 0.4) * 0.6,
                        s * 0.22,
                        s * (top - 0.4) * 0.35,
                    ),
                    [0xDE, 0xD8, 0xC6],
                );
            }
            rect(
                img,
                (x + s * 0.14) as i32,
                (fy - s * 1.12) as i32,
                (s * 0.1) as i32,
                (s * 0.06).max(1.0) as i32,
                flag,
                1.0,
            );
        }
    }
}

fn spaceship(img: &mut RgbaImage, x: f32, y: f32, s: f32, class: UnitClass, team: C) {
    let (len, wid) = match class {
        UnitClass::Infantry
        | UnitClass::Skirmisher
        | UnitClass::AirFighter
        | UnitClass::AirBomber => (0.42, 0.12),
        UnitClass::EliteInfantry | UnitClass::Cavalry => (0.55, 0.15),
        UnitClass::Armor | UnitClass::Naval => (0.72, 0.2),
        _ => (0.62, 0.17),
    };
    if class == UnitClass::Fortification {
        sphere(img, x, y, s * 0.3, [0x9A, 0xA0, 0xA8], 0.5);
        ellipse(img, x, y, s * 0.55, s * 0.08, [0x6A, 0x70, 0x78], 1.0);
        sphere(img, x, y - s * 0.02, s * 0.3, [0x9A, 0xA0, 0xA8], 0.5);
        return;
    }
    let hull = if class == UnitClass::Skirmisher {
        [0x3A, 0x40, 0x48]
    } else {
        [0xB8, 0xBE, 0xC6]
    };
    disc(
        img,
        x - s * len - s * 0.05,
        y,
        s * 0.07,
        [0x8A, 0xC8, 0xFF],
        0.6,
    );
    slab(
        img,
        &[
            (x - s * len, y - wid * s),
            (x + s * len * 0.6, y - wid * s * 0.7),
            (x + s * len, y),
            (x + s * len * 0.6, y + wid * s * 0.7),
            (x - s * len, y + wid * s),
        ],
        hull,
    );
    rect(
        img,
        (x - s * len * 0.8) as i32,
        (y - 1.0) as i32,
        (s * len * 1.3) as i32,
        2,
        team,
        0.9,
    );
    sphere(
        img,
        x + s * len * 0.25,
        y - wid * s * 0.2,
        wid * s * 0.45,
        [0x6A, 0x9A, 0xC8],
        0.8,
    );
}

// ------------------------------------------------------------------ faction colours

fn faction_colour(name: &str) -> C {
    match name.to_lowercase().as_str() {
        "blue" => [0x2E, 0x46, 0x7A],
        "red" => [0x9A, 0x2E, 0x26],
        "green" => [0x3E, 0x5A, 0x34],
        "yellow" | "gold" => [0x9A, 0x82, 0x3A],
        "white" => [0xD8, 0xD4, 0xCA],
        _ => [0x5A, 0x5A, 0x5E],
    }
}

/// Uniform colours for an era: (coat, trousers, helmet).
fn uniform(era: ArtEra, fac: C) -> (C, C, C) {
    match era {
        ArtEra::Ancient => (fac, [0x8A, 0x6E, 0x4E], [0xB0, 0x8A, 0x3E]),
        ArtEra::Gunpowder => (fac, [0xE0, 0xDC, 0xD0], [0x24, 0x26, 0x2C]),
        ArtEra::Industrial => {
            let drab = mix(fac, [0x6A, 0x68, 0x52], 0.72);
            (drab, shade(drab, 0.9), shade(drab, 0.85))
        }
        ArtEra::SciFi => {
            let a = mix(fac, [0xD8, 0xDC, 0xE0], 0.6);
            (a, shade(a, 0.9), a)
        }
        ArtEra::Fantasy => (
            mix(fac, [0x6E, 0x6A, 0x60], 0.25),
            [0x5A, 0x4E, 0x3E],
            STEEL,
        ),
    }
}

// ------------------------------------------------------------------ the miniature

#[allow(clippy::too_many_arguments)]
fn class_model(
    img: &mut RgbaImage,
    x: f32,
    fy: f32,
    r: f32,
    ut: &UnitType,
    era: ArtEra,
    space: bool,
    fac: C,
    team: C,
) {
    let (coat, legs, helm_c) = uniform(era, fac);
    let h = r * 0.62;
    if space {
        spaceship(img, x, fy - r * 0.32, r, ut.class, team);
        return;
    }
    if let Some(fig) = &ut.figure {
        if iconic(img, x, fy, r, fig) {
            return;
        }
    }
    let soldier = |helm: Helm, arm: Arm| {
        let mut k = Kit::new(coat, legs);
        k.helm = helm;
        k.helm_col = helm_c;
        k.arm = arm;
        k
    };
    match ut.class {
        UnitClass::Infantry | UnitClass::EliteInfantry | UnitClass::Skirmisher => {
            let elite = ut.class == UnitClass::EliteInfantry;
            let mut k = match (era, ut.class) {
                (_, _) if ut.is_engineer => soldier(
                    if era == ArtEra::Industrial {
                        Helm::Steel
                    } else {
                        Helm::Cap
                    },
                    Arm::Shovel,
                ),
                (ArtEra::Ancient, UnitClass::Skirmisher) => soldier(Helm::None, Arm::Bow),
                (ArtEra::Ancient, _) => soldier(Helm::Bronze, Arm::Spear),
                (ArtEra::Gunpowder, UnitClass::Skirmisher) => soldier(Helm::Cap, Arm::Rifle),
                (ArtEra::Gunpowder, _) => soldier(
                    if elite { Helm::Bearskin } else { Helm::Shako },
                    Arm::Musket,
                ),
                (ArtEra::Industrial, UnitClass::Skirmisher) => soldier(Helm::Cap, Arm::Rifle),
                (ArtEra::Industrial, _) => soldier(Helm::Steel, Arm::Rifle),
                (ArtEra::SciFi, _) => soldier(Helm::Armour, Arm::Blaster),
                (ArtEra::Fantasy, UnitClass::Skirmisher) => soldier(Helm::Hood, Arm::Bow),
                (ArtEra::Fantasy, _) => soldier(Helm::Conical, Arm::Spear),
            };
            if era == ArtEra::Ancient && ut.class != UnitClass::Skirmisher {
                k.shield = Some(shade(fac, 1.1));
            }
            if era == ArtEra::Fantasy && ut.class != UnitClass::Skirmisher {
                k.shield = Some(fac);
            }
            if elite && matches!(era, ArtEra::Ancient | ArtEra::Fantasy) {
                k.cloak = Some(fac);
            }
            if era == ArtEra::Fantasy && ut.class == UnitClass::Skirmisher {
                k.helm_col = [0x4E, 0x5E, 0x3A];
                k.cloak = Some([0x4E, 0x5E, 0x3A]);
            }
            // A section of three in loose formation.
            person(img, x - r * 0.22, fy - r * 0.1, h * 0.88, &k);
            person(img, x + r * 0.2, fy - r * 0.08, h * 0.88, &k);
            person(img, x, fy, h, &k);
        }
        UnitClass::Cavalry => {
            if era == ArtEra::SciFi {
                slab(
                    img,
                    &[
                        (x - r * 0.4, fy - r * 0.16),
                        (x + r * 0.45, fy - r * 0.2),
                        (x + r * 0.4, fy - r * 0.3),
                        (x - r * 0.35, fy - r * 0.3),
                    ],
                    [0x9A, 0xA0, 0xA8],
                );
                ellipse(
                    img,
                    x,
                    fy - r * 0.08,
                    r * 0.4,
                    r * 0.03,
                    [0x8A, 0xD8, 0xFF],
                    0.7,
                );
                person(
                    img,
                    x - r * 0.02,
                    fy - r * 0.22,
                    h * 0.72,
                    &soldier(Helm::Armour, Arm::Blaster),
                );
                return;
            }
            let coat_horse = [[0x6A, 0x46, 0x2A], [0x3A, 0x2C, 0x22], [0x9A, 0x86, 0x6A]]
                [(ut.cost as usize / 10) % 3];
            horse(img, x - r * 0.04, fy, h * 1.15, coat_horse);
            let k = soldier(
                match era {
                    ArtEra::Ancient => Helm::Bronze,
                    ArtEra::Gunpowder => Helm::Shako,
                    ArtEra::Industrial => Helm::Cap,
                    _ => Helm::Conical,
                },
                match era {
                    ArtEra::Ancient | ArtEra::Fantasy => Arm::Spear,
                    _ => Arm::Sword,
                },
            );
            person(img, x - r * 0.06, fy - h * 0.48, h * 0.78, &k);
        }
        UnitClass::Armor => match era {
            ArtEra::Ancient => {
                let grey = [0x8A, 0x86, 0x80];
                for lx in [-0.28f32, -0.1, 0.12, 0.28] {
                    cyl(
                        img,
                        (x + lx * r, fy - r * 0.3),
                        (x + lx * r, fy),
                        r * 0.1,
                        shade(grey, 0.9),
                    );
                }
                sphere(img, x, fy - r * 0.42, r * 0.3, grey, 0.05);
                sphere(img, x + r * 0.32, fy - r * 0.52, r * 0.15, grey, 0.05);
                cyl(
                    img,
                    (x + r * 0.42, fy - r * 0.5),
                    (x + r * 0.5, fy - r * 0.1),
                    r * 0.06,
                    grey,
                );
                stroke(
                    img,
                    (x + r * 0.38, fy - r * 0.45),
                    (x + r * 0.55, fy - r * 0.4),
                    (r * 0.03).max(1.0),
                    [0xF0, 0xE8, 0xD8],
                    1.0,
                );
                slab(
                    img,
                    &quad(x - r * 0.18, fy - r * 0.82, r * 0.3, r * 0.14),
                    fac,
                );
            }
            ArtEra::Fantasy => {
                let mut k = Kit::new([0x5A, 0x4E, 0x3E], [0x4A, 0x40, 0x34]);
                k.skin = [0x7A, 0x84, 0x6A];
                k.arm = Arm::Axe;
                person(img, x, fy, h * 1.45, &k);
            }
            ArtEra::Gunpowder => {
                horse(img, x - r * 0.04, fy, h * 1.15, [0x3A, 0x2C, 0x22]);
                let mut k = soldier(Helm::Steel, Arm::Sword);
                k.helm_col = STEEL;
                k.coat = shade(STEEL, 0.9);
                person(img, x - r * 0.06, fy - h * 0.48, h * 0.78, &k);
            }
            _ => tank(img, x, fy, r, mix(fac, [0x6A, 0x6E, 0x4E], 0.65), era),
        },
        UnitClass::Artillery | UnitClass::AntiAir => {
            gun(
                img,
                x + r * 0.05,
                fy,
                r,
                era,
                ut.class == UnitClass::AntiAir,
            );
            let crew = soldier(
                match era {
                    ArtEra::Ancient => Helm::Bronze,
                    ArtEra::Gunpowder => Helm::Shako,
                    ArtEra::Industrial => Helm::Steel,
                    ArtEra::SciFi => Helm::Armour,
                    ArtEra::Fantasy => Helm::Conical,
                },
                Arm::None,
            );
            person(img, x - r * 0.38, fy - r * 0.04, h * 0.82, &crew);
        }
        UnitClass::Naval => ship(img, x, fy, r, era, fac, ut.is_carrier),
        UnitClass::AirFighter | UnitClass::AirBomber => {
            let bomber = ut.class == UnitClass::AirBomber;
            let ay = fy - r * 0.55;
            cyl(
                img,
                (x, fy - r * 0.02),
                (x, ay),
                (r * 0.025).max(1.0),
                [0x3A, 0x3A, 0x3E],
            );
            ellipse(
                img,
                x + r * 0.05,
                fy - r * 0.02,
                r * 0.3,
                r * 0.06,
                [0x0A, 0x0A, 0x08],
                0.4,
            );
            match era {
                ArtEra::Industrial if bomber => {
                    slab(
                        img,
                        &[
                            (x - r * 0.62, ay - r * 0.1),
                            (x + r * 0.55, ay - r * 0.12),
                            (x + r * 0.62, ay),
                            (x + r * 0.55, ay + r * 0.12),
                            (x - r * 0.62, ay + r * 0.1),
                        ],
                        [0xB8, 0xBA, 0xB4],
                    );
                    slab(
                        img,
                        &quad(x - r * 0.12, ay + r * 0.1, r * 0.24, r * 0.07),
                        shade(fac, 1.0),
                    );
                }
                ArtEra::Industrial => {
                    slab(
                        img,
                        &quad(x - r * 0.12, ay - r * 0.2, r * 0.44, r * 0.05),
                        mix(fac, [0xC8, 0xC0, 0xA0], 0.6),
                    );
                    slab(
                        img,
                        &[
                            (x - r * 0.5, ay - r * 0.04),
                            (x + r * 0.32, ay - r * 0.08),
                            (x + r * 0.4, ay + r * 0.03),
                            (x - r * 0.5, ay + r * 0.04),
                        ],
                        [0xC8, 0xC0, 0xA0],
                    );
                    slab(
                        img,
                        &quad(x - r * 0.14, ay + r * 0.06, r * 0.44, r * 0.05),
                        mix(fac, [0xC8, 0xC0, 0xA0], 0.6),
                    );
                    stroke(
                        img,
                        (x - r * 0.05, ay - r * 0.16),
                        (x - r * 0.04, ay + r * 0.07),
                        1.0,
                        DARK,
                        1.0,
                    );
                    stroke(
                        img,
                        (x + r * 0.24, ay - r * 0.16),
                        (x + r * 0.25, ay + r * 0.07),
                        1.0,
                        DARK,
                        1.0,
                    );
                    ellipse(
                        img,
                        x + r * 0.43,
                        ay,
                        r * 0.02,
                        r * 0.12,
                        [0x7A, 0x6A, 0x5A],
                        0.8,
                    );
                    polygon(
                        img,
                        &[
                            (x - r * 0.48, ay),
                            (x - r * 0.56, ay - r * 0.14),
                            (x - r * 0.42, ay - r * 0.02),
                        ],
                        fac,
                        1.0,
                    );
                }
                ArtEra::SciFi => spaceship(img, x, ay, r, ut.class, fac),
                ArtEra::Fantasy => {
                    let body = if bomber {
                        [0x5A, 0x6A, 0x3A]
                    } else {
                        [0x6A, 0x4E, 0x32]
                    };
                    slab(
                        img,
                        &[
                            (x - r * 0.05, ay),
                            (x - r * 0.6, ay - r * 0.25),
                            (x - r * 0.45, ay + r * 0.04),
                        ],
                        shade(body, 0.9),
                    );
                    slab(
                        img,
                        &[
                            (x + r * 0.05, ay),
                            (x + r * 0.6, ay - r * 0.25),
                            (x + r * 0.45, ay + r * 0.04),
                        ],
                        shade(body, 0.9),
                    );
                    sphere(img, x, ay, r * 0.12, body, 0.1);
                    sphere(
                        img,
                        x + r * 0.06,
                        ay - r * 0.14,
                        r * 0.07,
                        if bomber { body } else { [0xEE, 0xEA, 0xE0] },
                        0.1,
                    );
                }
                _ => {
                    sphere(
                        img,
                        x,
                        ay - r * 0.15,
                        r * if bomber { 0.3 } else { 0.24 },
                        fac,
                        0.3,
                    );
                    for k in [-1.0f32, 1.0] {
                        stroke(
                            img,
                            (x + k * r * 0.15, ay),
                            (x + k * r * 0.06, ay + r * 0.16),
                            1.0,
                            DARK,
                            1.0,
                        );
                    }
                    slab(
                        img,
                        &quad(x - r * 0.08, ay + r * 0.15, r * 0.16, r * 0.08),
                        WOOD,
                    );
                }
            }
        }
        UnitClass::Fortification => match era {
            ArtEra::Industrial => {
                sphere(img, x, fy - r * 0.08, r * 0.38, [0x9A, 0x96, 0x8E], 0.1);
                rect(img, 0, 0, 0, 0, DARK, 0.0);
                slab(
                    img,
                    &quad(x - r * 0.4, fy - r * 0.08, r * 0.8, r * 0.1),
                    [0x8A, 0x86, 0x7E],
                );
                rect(
                    img,
                    (x - r * 0.2) as i32,
                    (fy - r * 0.24) as i32,
                    (r * 0.4) as i32,
                    (r * 0.05).max(1.0) as i32,
                    DARK,
                    1.0,
                );
            }
            ArtEra::SciFi => spaceship(img, x, fy - r * 0.3, r, UnitClass::Fortification, fac),
            ArtEra::Gunpowder => {
                slab(
                    img,
                    &[
                        (x - r * 0.5, fy),
                        (x + r * 0.5, fy),
                        (x + r * 0.36, fy - r * 0.32),
                        (x - r * 0.36, fy - r * 0.32),
                    ],
                    [0x7A, 0x84, 0x4A],
                );
                gun(img, x + r * 0.05, fy - r * 0.3, r * 0.7, era, false);
            }
            _ => {
                cyl(
                    img,
                    (x, fy),
                    (x, fy - r * 0.6),
                    r * 0.42,
                    [0x9A, 0x94, 0x88],
                );
                for k in 0..4 {
                    slab(
                        img,
                        &quad(
                            x - r * 0.21 + k as f32 * r * 0.12,
                            fy - r * 0.7,
                            r * 0.07,
                            r * 0.1,
                        ),
                        [0x9A, 0x94, 0x88],
                    );
                }
                rect(
                    img,
                    (x - r * 0.04) as i32,
                    (fy - r * 0.42) as i32,
                    (r * 0.08).max(1.0) as i32,
                    (r * 0.12) as i32,
                    DARK,
                    1.0,
                );
            }
        },
        UnitClass::Transport => {
            let body = if era == ArtEra::Industrial {
                [0x5A, 0x60, 0x4A]
            } else {
                WOOD
            };
            slab(
                img,
                &quad(x - r * 0.45, fy - r * 0.42, r * 0.6, r * 0.28),
                body,
            );
            slab(
                img,
                &quad(x + r * 0.15, fy - r * 0.36, r * 0.28, r * 0.22),
                shade(body, 1.1),
            );
            wheel(img, x - r * 0.3, fy - r * 0.1, r * 0.11);
            wheel(img, x + r * 0.28, fy - r * 0.1, r * 0.11);
        }
    }
}

/// Realistic versions of iconic campaign figures (see `FigureDef`); false for unknown kinds.
fn iconic(img: &mut RgbaImage, x: f32, fy: f32, r: f32, fig: &FigureDef) -> bool {
    let h = r * 0.66;
    let main = |d: C| hexc(&fig.main, d);
    let trim = |d: C| hexc(&fig.trim, d);
    let accent = |d: C| hexc(&fig.accent, d);
    let hair = |d: C| hexc(&fig.hair, d);
    let mut k = Kit::new(
        main([0x5A, 0x5A, 0x5E]),
        shade(main([0x5A, 0x5A, 0x5E]), 0.8),
    );
    match fig.kind.as_str() {
        "wizard" => {
            k.robe = Some(main([0x8E, 0x8E, 0x94]));
            k.coat = main([0x8E, 0x8E, 0x94]);
            k.helm = Helm::Wizard;
            k.helm_col = trim(shade(main([0x8E, 0x8E, 0x94]), 0.85));
            k.beard = Some(hair([0xEC, 0xEC, 0xEA]));
            k.arm = Arm::Staff;
            person(img, x, fy, h * 1.05, &k);
        }
        "wraith" => {
            k.robe = Some(main([0x14, 0x14, 0x18]));
            k.coat = main([0x14, 0x14, 0x18]);
            k.void_face = true;
            k.arm = Arm::Sword;
            person(img, x, fy, h * 1.1, &k);
        }
        "robed_knight" => {
            k.coat = trim([0xD6, 0xC6, 0xA4]);
            k.legs = shade(k.coat, 0.85);
            k.cloak = Some(main([0x6A, 0x46, 0x2C]));
            k.hair = Some(hair([0xB0, 0x62, 0x30]));
            k.beard = Some(hair([0xB0, 0x62, 0x30]));
            k.arm = Arm::Blade(accent([0x6F, 0xC8, 0xFF]));
            person(img, x, fy, h, &k);
        }
        "dark_knight" => {
            let b = main([0x16, 0x16, 0x1A]);
            k = Kit::new(b, b);
            k.cloak = Some(shade(b, 1.4));
            k.helm = Helm::Masked;
            k.helm_col = b;
            k.skin = b;
            k.arm = Arm::Blade(accent([0xFF, 0x3A, 0x30]));
            person(img, x, fy, h * 1.12, &k);
        }
        "trooper_t" | "trooper_lens" | "rebel" => {
            let armour = main([0xEE, 0xEE, 0xEA]);
            k = Kit::new(armour, armour);
            k.skin = DARK;
            k.arm = Arm::Blaster;
            k.helm_col = armour;
            if fig.kind == "trooper_t" {
                k.helm = Helm::TVisor;
                k.marking = Some(trim([0x3F, 0x7F, 0xD6]));
            } else if fig.kind == "trooper_lens" {
                k.helm = Helm::Lenses;
            } else {
                k.coat = trim([0xC8, 0xB8, 0x90]);
                k.legs = [0x4A, 0x4A, 0x44];
                k.skin = SKIN;
                k.helm = Helm::Steel;
                k.helm_col = [0xD8, 0xD0, 0xB8];
            }
            person(img, x - r * 0.22, fy - r * 0.1, h * 0.88, &k);
            person(img, x + r * 0.2, fy - r * 0.08, h * 0.88, &k);
            person(img, x, fy, h, &k);
        }
        "droid_thin" | "droid_heavy" => {
            let c = main(if fig.kind == "droid_thin" {
                [0xC8, 0xB8, 0x8E]
            } else {
                [0x6E, 0x7E, 0x94]
            });
            for (ox, oy, sc) in [
                (-0.22f32, -0.1f32, 0.88f32),
                (0.2, -0.08, 0.88),
                (0.0, 0.0, 1.0),
            ] {
                let (bx, by, hh) = (x + ox * r, fy + oy * r, h * sc);
                if fig.kind == "droid_thin" {
                    cyl(
                        img,
                        (bx - hh * 0.04, by - hh * 0.46),
                        (bx - hh * 0.05, by),
                        hh * 0.035,
                        c,
                    );
                    cyl(
                        img,
                        (bx + hh * 0.04, by - hh * 0.46),
                        (bx + hh * 0.05, by),
                        hh * 0.035,
                        c,
                    );
                    slab(
                        img,
                        &quad(bx - hh * 0.07, by - hh * 0.74, hh * 0.14, hh * 0.28),
                        c,
                    );
                    cyl(
                        img,
                        (bx, by - hh * 0.74),
                        (bx, by - hh * 0.86),
                        hh * 0.03,
                        c,
                    );
                    cyl(
                        img,
                        (bx - hh * 0.06, by - hh * 0.9),
                        (bx + hh * 0.16, by - hh * 0.88),
                        hh * 0.08,
                        c,
                    );
                    cyl(
                        img,
                        (bx + hh * 0.07, by - hh * 0.68),
                        (bx + hh * 0.2, by - hh * 0.6),
                        hh * 0.03,
                        c,
                    );
                } else {
                    cyl(
                        img,
                        (bx - hh * 0.06, by - hh * 0.4),
                        (bx - hh * 0.07, by),
                        hh * 0.08,
                        shade(c, 0.85),
                    );
                    cyl(
                        img,
                        (bx + hh * 0.06, by - hh * 0.4),
                        (bx + hh * 0.07, by),
                        hh * 0.08,
                        shade(c, 0.85),
                    );
                    slab(
                        img,
                        &[
                            (bx - hh * 0.18, by - hh * 0.8),
                            (bx + hh * 0.18, by - hh * 0.8),
                            (bx + hh * 0.12, by - hh * 0.4),
                            (bx - hh * 0.12, by - hh * 0.4),
                        ],
                        c,
                    );
                    cyl(
                        img,
                        (bx + hh * 0.2, by - hh * 0.75),
                        (bx + hh * 0.22, by - hh * 0.45),
                        hh * 0.09,
                        shade(c, 0.8),
                    );
                    cyl(
                        img,
                        (bx - hh * 0.2, by - hh * 0.75),
                        (bx - hh * 0.22, by - hh * 0.45),
                        hh * 0.09,
                        shade(c, 0.8),
                    );
                    sphere(img, bx, by - hh * 0.86, hh * 0.05, c, 0.4);
                }
            }
        }
        "cyborg" => {
            k.coat = main([0xE8, 0xE2, 0xD2]);
            k.legs = k.coat;
            k.cloak = Some(trim([0x4A, 0x55, 0x66]));
            k.skin = k.coat;
            k.arm = Arm::Blade(accent([0x4C, 0xC0, 0x5A]));
            person(img, x, fy, h * 1.1, &k);
            energy(
                img,
                (x - h * 0.18, fy - h * 0.58),
                (x - h * 0.4, fy - h * 1.05),
                (h * 0.025).max(1.0),
                [0x6F, 0xC8, 0xFF],
            );
        }
        "elf_archer" | "ranger" => {
            k.coat = trim([0x8A, 0xA0, 0x74]);
            k.legs = [0x5A, 0x5A, 0x44];
            k.cloak = Some(main([0x5A, 0x6E, 0x4A]));
            k.arm = Arm::Bow;
            if fig.kind == "elf_archer" {
                k.hair = Some(hair([0xE8, 0xD0, 0x80]));
            } else {
                k.helm = Helm::Hood;
                k.helm_col = main([0x4E, 0x5E, 0x3A]);
            }
            person(img, x - r * 0.18, fy - r * 0.08, h * 0.9, &k);
            person(img, x + r * 0.12, fy, h, &k);
        }
        "dwarf" => {
            k.coat = main([0x7A, 0x5E, 0x44]);
            k.legs = shade(k.coat, 0.8);
            k.helm = Helm::Horned;
            k.beard = Some(hair([0xA8, 0x52, 0x26]));
            k.arm = Arm::Axe;
            k.shield = Some([0x6A, 0x5A, 0x4A]);
            person(img, x - r * 0.2, fy - r * 0.08, h * 0.7, &k);
            person(img, x + r * 0.15, fy, h * 0.75, &k);
        }
        "orc" | "brute" => {
            let brute = fig.kind == "brute";
            k.skin = main(if brute {
                [0x5A, 0x52, 0x4A]
            } else {
                [0x6E, 0x7E, 0x4E]
            });
            k.coat = trim(if brute {
                [0x22, 0x20, 0x24]
            } else {
                [0x5A, 0x48, 0x36]
            });
            k.legs = shade(k.coat, 0.85);
            k.helm = Helm::Cap;
            k.helm_col = [0x4A, 0x46, 0x40];
            k.arm = if brute { Arm::Spear } else { Arm::Sword };
            if brute {
                k.shield = Some([0x1E, 0x1C, 0x20]);
            }
            let s = if brute { 1.05 } else { 0.9 };
            person(img, x - r * 0.22, fy - r * 0.1, h * 0.85 * s, &k);
            person(img, x + r * 0.2, fy - r * 0.08, h * 0.85 * s, &k);
            person(img, x, fy, h * s, &k);
            if brute {
                // White hand print on the front shield.
                for d in 0..4 {
                    stroke(
                        img,
                        (x - h * 0.2 + d as f32 * h * 0.03, fy - h * s * 0.5),
                        (x - h * 0.22 + d as f32 * h * 0.04, fy - h * s * 0.62),
                        1.0,
                        [0xF0, 0xF0, 0xEC],
                        1.0,
                    );
                }
            }
        }
        "winged_guard" => {
            k.coat = main([0x1E, 0x1E, 0x24]);
            k.legs = [0x3A, 0x3A, 0x40];
            k.helm = Helm::Winged;
            k.arm = Arm::Spear;
            person(img, x - r * 0.2, fy - r * 0.08, h * 0.9, &k);
            person(img, x + r * 0.12, fy, h, &k);
        }
        "horse_rider" | "wolf_rider" => {
            let wolf = fig.kind == "wolf_rider";
            let beast = if wolf {
                main([0x6E, 0x6A, 0x64])
            } else {
                hair([0x6A, 0x46, 0x2A])
            };
            horse(
                img,
                x - r * 0.04,
                fy,
                h * if wolf { 1.0 } else { 1.15 },
                beast,
            );
            if wolf {
                k.skin = trim([0x6E, 0x7E, 0x4E]);
                k.coat = [0x5A, 0x48, 0x36];
                k.arm = Arm::Sword;
            } else {
                k.coat = [0x7A, 0x6A, 0x50];
                k.cloak = Some(main([0x3E, 0x5E, 0x36]));
                k.helm = Helm::Bronze;
                k.arm = Arm::Spear;
            }
            person(img, x - r * 0.06, fy - h * 0.48, h * 0.78, &k);
        }
        "war_beast" => {
            let grey = main([0x8A, 0x86, 0x80]);
            for lx in [-0.3f32, -0.1, 0.12, 0.3] {
                cyl(
                    img,
                    (x + lx * r, fy - r * 0.32),
                    (x + lx * r, fy),
                    r * 0.12,
                    shade(grey, 0.9),
                );
            }
            sphere(img, x, fy - r * 0.46, r * 0.34, grey, 0.05);
            sphere(img, x + r * 0.36, fy - r * 0.56, r * 0.17, grey, 0.05);
            cyl(
                img,
                (x + r * 0.48, fy - r * 0.54),
                (x + r * 0.56, fy - r * 0.1),
                r * 0.07,
                grey,
            );
            for d in [0.0f32, 0.06] {
                stroke(
                    img,
                    (x + r * 0.42, fy - r * (0.48 - d)),
                    (x + r * 0.64, fy - r * (0.44 - d)),
                    (r * 0.03).max(1.0),
                    [0xF0, 0xE8, 0xD8],
                    1.0,
                );
            }
            slab(
                img,
                &quad(x - r * 0.22, fy - r * 1.05, r * 0.36, r * 0.3),
                WOOD,
            );
            rect(
                img,
                (x - r * 0.04) as i32,
                (fy - r * 1.2) as i32,
                (r * 0.12) as i32,
                (r * 0.08) as i32,
                trim([0x9A, 0x2E, 0x26]),
                1.0,
            );
        }
        "dark_tower" => {
            let r = r * 0.72;
            let st = main([0x20, 0x1E, 0x22]);
            slab(
                img,
                &[
                    (x - r * 0.32, fy),
                    (x + r * 0.32, fy),
                    (x + r * 0.16, fy - r * 0.95),
                    (x - r * 0.16, fy - r * 0.95),
                ],
                st,
            );
            for s in [-1.0f32, 1.0] {
                polygon(
                    img,
                    &[
                        (x + s * r * 0.16, fy - r * 0.95),
                        (x + s * r * 0.3, fy - r * 1.2),
                        (x + s * r * 0.05, fy - r * 0.98),
                    ],
                    shade(st, 1.3),
                    1.0,
                );
            }
            ellipse(
                img,
                x,
                fy - r * 1.05,
                r * 0.16,
                r * 0.08,
                accent([0xF2, 0x7A, 0x22]),
                1.0,
            );
            ellipse(
                img,
                x,
                fy - r * 1.05,
                r * 0.1,
                r * 0.05,
                [0xFF, 0xD8, 0x5A],
                1.0,
            );
            stroke(
                img,
                (x, fy - r * 1.11),
                (x, fy - r * 0.99),
                (r * 0.025).max(1.0),
                [0x10, 0x08, 0x04],
                1.0,
            );
        }
        "walker_quad" | "walker_six" => {
            let r = r * 0.85;
            let c = main([0xA8, 0xAC, 0xB2]);
            let legs: &[f32] = if fig.kind == "walker_six" {
                &[-0.42, -0.25, -0.08, 0.08, 0.25, 0.42]
            } else {
                &[-0.32, -0.16, 0.12, 0.28]
            };
            for &lx in legs {
                cyl(
                    img,
                    (x + lx * r, fy - r * 0.55),
                    (x + lx * r, fy - r * 0.05),
                    r * 0.06,
                    shade(c, 0.85),
                );
                slab(
                    img,
                    &quad(x + lx * r - r * 0.05, fy - r * 0.06, r * 0.1, r * 0.06),
                    shade(c, 0.7),
                );
            }
            slab(
                img,
                &quad(x - r * 0.45, fy - r * 0.85, r * 0.8, r * 0.32),
                c,
            );
            slab(
                img,
                &[
                    (x + r * 0.38, fy - r * 0.82),
                    (x + r * 0.64, fy - r * 0.78),
                    (x + r * 0.64, fy - r * 0.6),
                    (x + r * 0.38, fy - r * 0.56),
                ],
                shade(c, 1.05),
            );
            cyl(
                img,
                (x + r * 0.62, fy - r * 0.6),
                (x + r * 0.74, fy - r * 0.6),
                r * 0.03,
                DARK,
            );
            if fig.kind == "walker_six" {
                rect(
                    img,
                    (x - r * 0.45) as i32,
                    (fy - r * 0.68) as i32,
                    (r * 0.8) as i32,
                    2,
                    trim([0x3F, 0x7F, 0xD6]),
                    1.0,
                );
            }
        }
        "walker_biped" => {
            let c = main([0xA8, 0xAC, 0xB2]);
            for s in [-1.0f32, 1.0] {
                cyl(
                    img,
                    (x + s * r * 0.1, fy - r * 0.55),
                    (x + s * r * 0.18, fy - r * 0.3),
                    r * 0.06,
                    shade(c, 0.85),
                );
                cyl(
                    img,
                    (x + s * r * 0.18, fy - r * 0.3),
                    (x + s * r * 0.1, fy - r * 0.04),
                    r * 0.06,
                    shade(c, 0.85),
                );
            }
            slab(
                img,
                &[
                    (x - r * 0.24, fy - r * 0.9),
                    (x + r * 0.3, fy - r * 0.88),
                    (x + r * 0.34, fy - r * 0.62),
                    (x - r * 0.24, fy - r * 0.56),
                ],
                c,
            );
            rect(
                img,
                (x + r * 0.06) as i32,
                (fy - r * 0.8) as i32,
                (r * 0.2) as i32,
                2,
                DARK,
                1.0,
            );
        }
        "fighter_hex" | "fighter_x" | "droid_fighter" => {
            let ay = fy - r * 0.55;
            cyl(img, (x, fy - r * 0.02), (x, ay), (r * 0.025).max(1.0), DARK);
            ellipse(
                img,
                x + r * 0.05,
                fy - r * 0.02,
                r * 0.3,
                r * 0.06,
                [0x0A, 0x0A, 0x08],
                0.4,
            );
            let c = main([0xA8, 0xAE, 0xB8]);
            match fig.kind.as_str() {
                "fighter_hex" => {
                    for s in [-1.0f32, 1.0] {
                        let wx = x + s * r * 0.42;
                        let hexw: Vec<(f32, f32)> = (0..6)
                            .map(|i| {
                                let a = i as f32 * std::f32::consts::FRAC_PI_3
                                    + std::f32::consts::FRAC_PI_6;
                                (wx + a.cos() * r * 0.13, ay + a.sin() * r * 0.4)
                            })
                            .collect();
                        slab(img, &hexw, [0x30, 0x34, 0x3C]);
                        cyl(img, (x + s * r * 0.1, ay), (wx, ay), r * 0.05, c);
                    }
                    sphere(img, x, ay, r * 0.14, c, 0.5);
                    disc(img, x, ay, r * 0.06, [0x20, 0x24, 0x2C], 1.0);
                }
                "fighter_x" => {
                    let stripe = trim([0xC8, 0x4A, 0x3A]);
                    for s in [-1.0f32, 1.0] {
                        slab(
                            img,
                            &[
                                (x - r * 0.12, ay),
                                (x, ay),
                                (x - r * 0.26, ay + s * r * 0.36),
                                (x - r * 0.38, ay + s * r * 0.36),
                            ],
                            main([0xE2, 0xE0, 0xDA]),
                        );
                        rect(
                            img,
                            (x - r * 0.3) as i32,
                            (ay + s * r * 0.26) as i32,
                            (r * 0.06) as i32,
                            2,
                            stripe,
                            1.0,
                        );
                        cyl(
                            img,
                            (x - r * 0.38, ay + s * r * 0.38),
                            (x + r * 0.1, ay + s * r * 0.38),
                            r * 0.025,
                            [0x6A, 0x6E, 0x74],
                        );
                    }
                    slab(
                        img,
                        &[
                            (x - r * 0.4, ay - r * 0.06),
                            (x + r * 0.55, ay - r * 0.02),
                            (x + r * 0.55, ay + r * 0.02),
                            (x - r * 0.4, ay + r * 0.06),
                        ],
                        main([0xE2, 0xE0, 0xDA]),
                    );
                    rect(
                        img,
                        (x + r * 0.1) as i32,
                        (ay - 1.0) as i32,
                        (r * 0.2) as i32,
                        2,
                        stripe,
                        1.0,
                    );
                }
                _ => {
                    for s in [-1.0f32, 1.0] {
                        slab(
                            img,
                            &[
                                (x + s * r * 0.08, ay - r * 0.05),
                                (x + s * r * 0.58, ay - r * 0.24),
                                (x + s * r * 0.48, ay + r * 0.05),
                                (x + s * r * 0.28, ay + r * 0.14),
                            ],
                            main([0x8A, 0x60, 0x48]),
                        );
                    }
                    sphere(
                        img,
                        x,
                        ay,
                        r * 0.1,
                        shade(main([0x8A, 0x60, 0x48]), 1.2),
                        0.3,
                    );
                }
            }
        }
        "wedge_ship" | "sphere_station" | "ring_ship" | "hover_wedge" => {
            let c = main([0xB8, 0xBC, 0xC4]);
            let cy = fy - r * 0.4;
            match fig.kind.as_str() {
                "wedge_ship" => {
                    slab(
                        img,
                        &[
                            (x + r * 0.7, cy),
                            (x - r * 0.55, cy - r * 0.3),
                            (x - r * 0.55, cy + r * 0.22),
                        ],
                        c,
                    );
                    if fig.trim.is_some() {
                        stroke(
                            img,
                            (x + r * 0.4, cy - r * 0.04),
                            (x - r * 0.3, cy - r * 0.2),
                            (r * 0.05).max(1.0),
                            trim([0xC8, 0x3A, 0x30]),
                            1.0,
                        );
                    }
                    slab(
                        img,
                        &quad(x - r * 0.46, cy - r * 0.5, r * 0.16, r * 0.22),
                        c,
                    );
                    slab(
                        img,
                        &quad(x - r * 0.55, cy - r * 0.54, r * 0.34, r * 0.06),
                        shade(c, 1.1),
                    );
                    for k in 0..3 {
                        disc(
                            img,
                            x - r * 0.56,
                            cy + r * (-0.12 + k as f32 * 0.12),
                            r * 0.04,
                            [0x8A, 0xC8, 0xFF],
                            1.0,
                        );
                    }
                }
                "sphere_station" => {
                    sphere(img, x, cy - r * 0.05, r * 0.45, c, 0.3);
                    stroke(
                        img,
                        (x - r * 0.45, cy - r * 0.03),
                        (x + r * 0.45, cy - r * 0.03),
                        (r * 0.03).max(1.0),
                        shade(c, 0.5),
                        1.0,
                    );
                    disc(
                        img,
                        x + r * 0.15,
                        cy - r * 0.22,
                        r * 0.1,
                        shade(c, 0.7),
                        1.0,
                    );
                    disc(
                        img,
                        x + r * 0.15,
                        cy - r * 0.22,
                        r * 0.03,
                        accent([0x6F, 0xE0, 0x6A]),
                        1.0,
                    );
                }
                "ring_ship" => {
                    ellipse(img, x, cy, r * 0.62, r * 0.26, shade(c, 0.9), 1.0);
                    ellipse(img, x, cy, r * 0.38, r * 0.13, [0x04, 0x06, 0x0C], 1.0);
                    sphere(img, x, cy, r * 0.17, c, 0.4);
                }
                _ => tank(img, x, fy, r, c, ArtEra::SciFi),
            }
        }
        _ => return false,
    }
    true
}

/// A painted miniature on a round base for `unit`, standing in the hex centred at (cx, cy).
pub(super) fn draw_miniature(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    r: f32,
    unit: &Unit,
    game: &GameState,
    other_layer: bool,
) {
    let ut = game.unit_type(&unit.type_id);
    let eff = game.unit_effective_type(unit);
    let own = unit.side == Side::Player;
    let can_act = own && game.unit_can_act(unit);
    let team = if own {
        [0x3A, 0x6E, 0xA8]
    } else {
        [0xB0, 0x40, 0x34]
    };
    let fac_name = if own {
        &game.campaign.meta.player_faction.color
    } else {
        &game.campaign.meta.enemy_faction.color
    };
    let fac = faction_colour(fac_name);
    let era = game.campaign.meta.art_era_for(&game.scenario);
    let space = game.active_theme() == CampaignTheme::Space;
    let (x, y) = (cx as f32, cy as f32);
    let (bx, by, brx, bry) = (x, y + r * 0.36, r * 0.68, r * 0.23);

    // Base: shadow, rim edge in the side's colour, flocked top.
    ellipse(
        img,
        bx + r * 0.07,
        by + r * 0.06,
        brx * 1.04,
        bry * 1.1,
        [0x00, 0x00, 0x00],
        0.45,
    );
    ellipse(img, bx, by + r * 0.05, brx, bry, shade(team, 0.7), 1.0);
    ellipse(img, bx, by, brx, bry, team, 1.0);
    let flock = if space {
        [0x1A, 0x1E, 0x26]
    } else {
        [0x4E, 0x52, 0x36]
    };
    for py in (by - bry * 0.82) as i32..=(by + bry * 0.82) as i32 {
        for px in (bx - brx * 0.9) as i32..=(bx + brx * 0.9) as i32 {
            let (dx, dy) = (
                (px as f32 + 0.5 - bx) / (brx * 0.9),
                (py as f32 + 0.5 - by) / (bry * 0.82),
            );
            if dx * dx + dy * dy <= 1.0 {
                let n = h01(px, py, 3);
                blend(img, px, py, shade(flock, 0.85 + n * 0.3), 1.0);
            }
        }
    }

    // The model, painted onto a separate layer so spent units can be greyed without the base.
    let (mx0, my0) = ((x - r * 1.2).max(0.0) as i32, (y - r * 1.6).max(0.0) as i32);
    let (mx1, my1) = (
        ((x + r * 1.2) as i32).min(img.width() as i32 - 1),
        ((y + r * 0.7) as i32).min(img.height() as i32 - 1),
    );
    let before: Vec<[u8; 4]> = if own && !can_act {
        (my0..=my1)
            .flat_map(|py| (mx0..=mx1).map(move |px| (px, py)))
            .map(|(px, py)| img.get_pixel(px as u32, py as u32).0)
            .collect()
    } else {
        Vec::new()
    };
    class_model(img, x, by + bry * 0.25, r * 1.3, eff, era, space, fac, team);
    if unit.embarked && !space && eff.id != ut.id {
        // Carried by organic transport: the vehicle model is shown; nothing else to add.
    }
    if !before.is_empty() {
        let w = (mx1 - mx0 + 1) as usize;
        for py in my0..=my1 {
            for px in mx0..=mx1 {
                let i = (py - my0) as usize * w + (px - mx0) as usize;
                let old = before[i];
                let p = img.get_pixel_mut(px as u32, py as u32);
                if p.0 != old {
                    let g = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as f32;
                    for c in 0..3 {
                        p[c] = (p[c] as f32 * 0.3 + g * 0.55) as u8;
                    }
                }
            }
        }
    }

    // Strength plate (front left of the base), rank and readiness.
    let sc = if r >= 40.0 { 2 } else { 1 };
    let s_txt = unit.strength.to_string();
    let tw = s_txt.chars().count() as i32 * 4 * sc - sc;
    let (pw, ph) = (tw + 4 * sc, 5 * sc + 3 * sc);
    let (plx, ply) = ((bx - brx * 0.95) as i32, (by + bry * 0.2) as i32);
    rect(img, plx + 1, ply + 1, pw, ph, [0x00, 0x00, 0x00], 0.5);
    rect(img, plx, ply, pw, ph, [0x1E, 0x20, 0x22], 1.0);
    rect(img, plx, ply, pw, 1, [0x5A, 0x5E, 0x62], 1.0);
    draw_text(
        img,
        plx + 2 * sc,
        ply + (ph - 5 * sc) / 2,
        &s_txt,
        sc,
        if own && unit.is_core {
            GOLD
        } else {
            [0xEE, 0xEC, 0xE4]
        },
    );
    let stars = unit.stars();
    for k in 0..stars {
        star(img, plx + k * 6, ply - 6, 1);
    }
    if own {
        let (can_move, can_attack) = game.unit_action_flags(unit);
        for (i, (on, c)) in [
            (
                can_move,
                if ut.has_recon_move() {
                    GOLD
                } else {
                    [0x6E, 0xC8, 0x6A]
                },
            ),
            (can_attack, [0xE0, 0x56, 0x48]),
        ]
        .into_iter()
        .enumerate()
        {
            let (gx, gy) = (bx + brx * 0.78, by + bry * (-0.2 + i as f32 * 0.7));
            if on {
                sphere(img, gx, gy, (r * 0.05).max(2.0), c, 0.8);
            } else {
                disc(img, gx, gy, (r * 0.035).max(1.5), [0x3A, 0x3A, 0x3C], 1.0);
            }
        }
    }
    if ut.aura_bonus > 0 || game.aura_bonus_for(unit.id) > 0 {
        sphere(
            img,
            bx - brx * 0.7,
            by - bry * 1.4,
            (r * if ut.aura_bonus > 0 { 0.06 } else { 0.04 }).max(2.0),
            GOLD,
            0.9,
        );
    }
    if other_layer {
        let (ax, ay) = (bx + brx * 0.95, by - bry * 1.6);
        polygon(
            img,
            &[
                (ax, ay - r * 0.08),
                (ax + r * 0.07, ay + r * 0.04),
                (ax - r * 0.07, ay + r * 0.04),
            ],
            GOLD,
            1.0,
        );
    }
}
