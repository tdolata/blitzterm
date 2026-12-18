//! Shared drawing primitives for board styles: colour maths, blended pixels, discs, strokes,
//! flat-top hex geometry and a small 3×5 pixel font with Polish letters.

use crate::hex::Hex;
use image::RgbaImage;

pub(super) type C = [u8; 3];

// Staff-table palette (see `ui::menu::pal`).
pub(super) const TABLE: C = [0x17, 0x20, 0x1D];
pub(super) const PAPER: C = [0xE6, 0xDF, 0xCB];
pub(super) const BLUE: C = [0x79, 0xA6, 0xCF];
pub(super) const RED: C = [0xCC, 0x6B, 0x5E];
pub(super) const BRASS: C = [0xC9, 0xA6, 0x4E];
pub(super) const INK: C = [0x0E, 0x13, 0x10];

// ------------------------------------------------------------------ primitives

pub(super) fn mix(a: C, b: C, t: f32) -> C {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

pub(super) fn shade(c: C, f: f32) -> C {
    let m = |v: u8| (v as f32 * f).round().clamp(0.0, 255.0) as u8;
    [m(c[0]), m(c[1]), m(c[2])]
}

pub(super) fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

pub(super) fn h01(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) & 0xFFFF) as f32 / 65_536.0
}

pub(super) fn blend(img: &mut RgbaImage, x: i32, y: i32, c: C, a: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let p = img.get_pixel_mut(x as u32, y as u32);
    let a = a.clamp(0.0, 1.0);
    for i in 0..3 {
        p[i] = (p[i] as f32 * (1.0 - a) + c[i] as f32 * a).round() as u8;
    }
}

pub(super) fn put(img: &mut RgbaImage, x: i32, y: i32, c: C) {
    blend(img, x, y, c, 1.0);
}

pub(super) fn rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, c: C, a: f32) {
    for yy in y..y + h {
        for xx in x..x + w {
            blend(img, xx, yy, c, a);
        }
    }
}

pub(super) fn disc(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, c: C, a: f32) {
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

pub(super) fn ellipse(img: &mut RgbaImage, cx: f32, cy: f32, rx: f32, ry: f32, c: C, a: f32) {
    for y in (cy - ry).floor() as i32..=(cy + ry).ceil() as i32 {
        for x in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
            let (dx, dy) = ((x as f32 + 0.5 - cx) / rx.max(0.5), (y as f32 + 0.5 - cy) / ry.max(0.5));
            if dx * dx + dy * dy <= 1.0 {
                blend(img, x, y, c, a);
            }
        }
    }
}

pub(super) fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy) = (bx - ax, by - ay);
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0 { (((px - ax) * vx + (py - ay) * vy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (qx, qy) = (ax + vx * t, ay + vy * t);
    ((px - qx).powi(2) + (py - qy).powi(2)).sqrt()
}

/// Round-capped stroke of width `w`, blended once per pixel (no alpha build-up).
pub(super) fn stroke(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), w: f32, c: C, alpha: f32) {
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

pub(super) fn inside_hex(dx: f32, dy: f32, r: f32) -> bool {
    let (ax, ay) = (dx.abs(), dy.abs());
    let h = r * 0.866_025_4;
    ay <= h && ax <= r && 0.866_025_4 * ax + 0.5 * ay <= h
}

pub(super) fn for_hex_pixels(cx: i32, cy: i32, r: f32, mut f: impl FnMut(i32, i32, f32, f32)) {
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

pub(super) fn wash_hex(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, c: C, a: f32) {
    for_hex_pixels(cx, cy, r, |x, y, _, _| blend(img, x, y, c, a));
}

/// Vertex `i` of a flat-top hex (angle 60·i°).
pub(super) fn vertex(cx: f32, cy: f32, r: f32, i: usize) -> (f32, f32) {
    let a = (i as f32) * std::f32::consts::FRAC_PI_3;
    (cx + r * a.cos(), cy + r * a.sin())
}

/// Edge index (between vertex e and e+1) for a neighbour direction as ordered by `Hex::neighbors`
/// (0 = NE, 1 = SE, 2 = S, 3 = SW, 4 = NW, 5 = N).
pub(super) const DIR_EDGE: [usize; 6] = [5, 0, 1, 2, 3, 4];

pub(super) fn edge_mid(cx: f32, cy: f32, r: f32, dir: usize) -> (f32, f32) {
    let e = DIR_EDGE[dir];
    let (a, b) = (vertex(cx, cy, r, e), vertex(cx, cy, r, (e + 1) % 6));
    ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
}

#[allow(clippy::too_many_arguments)]
/// Hex outline; `frac` < 1 draws only the corner portions of each edge (bracket style).
pub(super) fn hex_outline(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, w: f32, c: C, a: f32, frac: f32) {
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

// ------------------------------------------------------------------ pixel font (3×5)

/// 5-row pixel glyph: (row bits, width, diacritic mark). Most glyphs are 3 px wide; M, N and W
/// get 4 px so they stay unmistakable. Marks: 1 = dot/acute above, 2 = ogonek below, 3 = stroke.
pub(super) fn glyph(ch: char) -> Option<([u8; 5], i32, i8)> {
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

pub(super) fn draw_text(img: &mut RgbaImage, x: i32, y: i32, s: &str, sc: i32, c: C) {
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
pub(super) fn star(img: &mut RgbaImage, x: i32, y: i32, sc: i32) {
    const S: [u8; 5] = [0b00100, 0b01110, 0b11111, 0b01110, 0b01010];
    for (ry, bits) in S.iter().enumerate() {
        for rx in 0..5 {
            if bits >> (4 - rx) & 1 == 1 {
                rect(img, x + rx * sc, y + ry as i32 * sc, sc, sc, BRASS, 1.0);
            }
        }
    }
}


/// Scatters `n` points inside the hex interior (deterministic per hex and `seed`), sorted top to bottom.
pub(super) fn scatter_seeded(hex: Hex, seed: u32, n: usize, spread: f32, r: f32, min_gap: f32) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    let mut k = 0u32;
    while pts.len() < n && k < 240 {
        let a = h01(hex.col, hex.row, seed.wrapping_add(17 + k)) * std::f32::consts::TAU;
        let d = h01(hex.col, hex.row, seed.wrapping_add(91 + k)).sqrt() * spread * r;
        let p = (a.cos() * d, a.sin() * d * 0.85);
        if pts.iter().all(|q: &(f32, f32)| ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt() > min_gap * r) {
            pts.push(p);
        }
        k += 1;
    }
    pts.sort_by(|a, b| a.1.total_cmp(&b.1));
    pts
}

/// Fills a polygon (even-odd rule).
pub(super) fn polygon(img: &mut RgbaImage, pts: &[(f32, f32)], c: C, a: f32) {
    if pts.len() < 3 {
        return;
    }
    let y0 = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32;
    let y1 = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;
    let x0 = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor() as i32;
    let x1 = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32;
    let n = pts.len();
    for y in y0..=y1 {
        let py = y as f32 + 0.5;
        for x in x0..=x1 {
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
                blend(img, x, y, c, a);
            }
        }
    }
}
