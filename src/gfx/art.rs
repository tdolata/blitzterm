//! Hand-built pixel art for the Main Menu: the title banner (a dawn battlefield with a procession of
//! silhouettes from every era marching toward the program emblem) and the emblem itself (a hex with a
//! lightning bolt), which also serves as the startup splash. Everything is drawn at a low internal
//! resolution and upscaled with nearest-neighbour sampling so pixels stay crisp at any terminal size.

use image::{imageops::FilterType, Rgba, RgbaImage};

type Rgb = [u8; 3];

// Menu palette (see `ui::menu::pal`) plus scene tones derived from it.
const PAPER: Rgb = [0xF2, 0xEB, 0xD8];
const BRASS: Rgb = [0xD4, 0xAF, 0x4A];
const BRASS_DEEP: Rgb = [0x9A, 0x74, 0x26];
const INK: Rgb = [0x0B, 0x10, 0x0E];
const EMBLEM_FIELD: Rgb = [0x1C, 0x28, 0x24];
const FLASH: Rgb = [0xF4, 0xA6, 0x48];

const SKY: [(f32, Rgb); 5] = [
    (0.00, [0x12, 0x1A, 0x24]),
    (0.38, [0x1F, 0x2E, 0x3A]),
    (0.64, [0x3E, 0x4C, 0x4C]),
    (0.84, [0x8E, 0x7C, 0x50]),
    (1.00, [0xE2, 0xB6, 0x5C]),
];
const HILL_FAR: Rgb = [0x4A, 0x56, 0x52];
const HILL_MID: Rgb = [0x2C, 0x3A, 0x36];
const RIDGE: Rgb = [0x17, 0x21, 0x1D];
const GROUND: Rgb = [0x0E, 0x14, 0x12];
const SMOKE: Rgb = [0x7A, 0x78, 0x6C];

/// 4×4 ordered-dither thresholds (0..16).
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

fn dither(x: i32, y: i32, t: f32) -> bool {
    (t.clamp(0.0, 1.0) * 16.0) > BAYER[(y & 3) as usize][(x & 3) as usize] as f32 + 0.5
}

fn put(img: &mut RgbaImage, x: i32, y: i32, c: Rgb) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, Rgba([c[0], c[1], c[2], 255]));
    }
}

fn get(img: &RgbaImage, x: i32, y: i32) -> Option<Rgb> {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        let p = img.get_pixel(x as u32, y as u32);
        Some([p[0], p[1], p[2]])
    } else {
        None
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

fn hash01(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65_536.0
}

/// Stamps a `#`-bitmap with its top-left at (x, y); `mirror` flips it horizontally.
fn stamp(img: &mut RgbaImage, x: i32, y: i32, rows: &[&str], c: Rgb, mirror: bool) {
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
    for (ry, row) in rows.iter().enumerate() {
        for (rx, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                let px = if mirror { x + w - 1 - rx as i32 } else { x + rx as i32 };
                put(img, px, y + ry as i32, c);
            }
        }
    }
}

// ---------------------------------------------------------------- silhouettes (all facing right)

const LEGIONARY: &[&str] = &[
    "....#....#", "...###...#", "...###...#", "....#....#", ".######..#", "##.####.##", "##.####..#",
    "##.####..#", "##.###...#", "##.###...#", "...#.#...#", "...#.#...#", "...#.#...#", "..##.##..#",
];
const CAVALRY: &[&str] = &[
    "......#.....#...", ".....###....#...", "......#....#....", ".....####.#.....", ".....####...##..",
    "......##...####.", "..###########.##", ".############...", "#############...", "#.##########....",
    "..##.....##.....", "..#.#....#.#....", ".#..#...#...#...", ".#...#..#....#..",
];
const CANNON: &[&str] = &[
    "...........##.", ".........####.", ".......####...", ".....#####....", "...######.....",
    "..###..###....", ".##...#####...", ".#.#.##.#.##..", ".##...#####...",
];
const FLAG_BEARER: &[&str] = &[
    ".#######..", ".########.", ".#######..", ".######...", ".#........", ".#..##....", ".#..##....",
    ".#.####...", ".######...", ".#.####...", ".#.####...", ".#..##....", ".#..##....", ".#.#..#...",
    ".#.#..#...", "..##..##..",
];
const TANK: &[&str] = &[
    ".......######.........", "......################", "......########........",
    "..##################..", ".####################.", "######################",
    "#.##.##.##.##.##.##.##", ".####################.", "..##################..",
];
const WALKER: &[&str] = &[
    "..######....", ".########...", "###########.", ".#########.#", "..######....", "...####.....",
    "..##..##....", "..#....#....", ".##....##...", ".#......#...", "##......##..", "#........#..",
    "#........#..", "##......##..", "###....###..",
];
const RIFLEMAN: &[&str] = &[
    "...##.....", "..####....", "...##.....", "..####....", ".#######..", "#.####.###", "..####....",
    "..####....", "..#..#....", "..#..#....", "..#..#....", "..#..#....", ".##..##...",
];
const PLANE: &[&str] = &["..#.......", "##########", "..######.#", "...#..#..."];

/// Draws a sprite standing on the ridge (its bottom row rests on `ground_y`).
fn place_on_ridge(img: &mut RgbaImage, cx: i32, ground_y: i32, rows: &[&str], mirror: bool) -> (i32, i32) {
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
    let h = rows.len() as i32;
    let x = cx - w / 2;
    let y = ground_y - h + 1;
    stamp(img, x, y, rows, INK, mirror);
    (x, y)
}

// ---------------------------------------------------------------- emblem

/// The program emblem: a flat-top hex field with a brass rim and a paper lightning bolt.
/// `cx, cy, r` are in output pixels; geometry is evaluated per pixel so it works at any size.
fn draw_emblem(img: &mut RgbaImage, cx: f32, cy: f32, r: f32) {
    let rim = (r * 0.14).max(1.0);
    let inside = |dx: f32, dy: f32, rr: f32| {
        let (ax, ay) = (dx.abs(), dy.abs());
        let h = rr * 0.866_025_4;
        ay <= h && ax <= rr && (0.866_025_4 * ax + 0.5 * ay) <= h
    };
    // Bolt polygon in unit-hex coordinates (x ∈ [-1, 1], y down).
    const BOLT: [(f32, f32); 7] =
        [(0.18, -0.72), (0.48, -0.72), (0.16, -0.10), (0.40, -0.10), (-0.26, 0.76), (-0.02, 0.06), (-0.30, 0.06)];
    let in_bolt = |x: f32, y: f32| {
        let mut c = false;
        let n = BOLT.len();
        for i in 0..n {
            let (xi, yi) = BOLT[i];
            let (xj, yj) = BOLT[(i + n - 1) % n];
            if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
                c = !c;
            }
        }
        c
    };
    let (x0, x1) = ((cx - r - 2.0).floor() as i32, (cx + r + 2.0).ceil() as i32);
    let (y0, y1) = ((cy - r - 2.0).floor() as i32, (cy + r + 2.0).ceil() as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if !inside(dx, dy, r + 1.0) {
                continue;
            }
            let c = if !inside(dx, dy, r) {
                INK
            } else if !inside(dx, dy, r - rim) {
                // Brass rim, lit from the top.
                if dy < 0.0 { BRASS } else { BRASS_DEEP }
            } else {
                let (ux, uy) = (dx / r, dy / r);
                if in_bolt(ux, uy) {
                    PAPER
                } else if in_bolt(ux - 0.07, uy - 0.07) {
                    BRASS_DEEP // bolt drop shadow
                } else if in_bolt(ux + 0.05, uy) || in_bolt(ux - 0.05, uy) || in_bolt(ux, uy + 0.05) {
                    INK // bolt keyline
                } else {
                    EMBLEM_FIELD
                }
            };
            put(img, x, y, c);
        }
    }
}

/// The emblem alone on a transparent canvas (used by the startup splash).
pub fn render_emblem(w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::new(w.max(1), h.max(1));
    let r = (w as f32 / 2.0 - 1.5).min(h as f32 / 1.732 - 1.5).max(2.0);
    draw_emblem(&mut img, w as f32 / 2.0, h as f32 / 2.0, r);
    img
}

// ---------------------------------------------------------------- wordmark

/// Bold pixel wordmark glyphs, 11 rows high (x-height starts at row 3).
fn glyph(ch: char) -> &'static [&'static str] {
    match ch {
        'B' => &["######.", "##...##", "##...##", "##...##", "######.", "##...##", "##...##", "##...##", "##...##", "##...##", "######."],
        'l' => &["##.", "##.", "##.", "##.", "##.", "##.", "##.", "##.", "##.", "##.", "###"],
        'i' => &["##", "..", "..", "##", "##", "##", "##", "##", "##", "##", "##"],
        't' => &[".....", ".##..", ".##..", "#####", ".##..", ".##..", ".##..", ".##..", ".##..", ".##..", "..###"],
        'z' => &["......", "......", "......", "######", "....##", "...##.", "..##..", ".##...", "##....", "##....", "######"],
        'T' => &["########", "########", "...##...", "...##...", "...##...", "...##...", "...##...", "...##...", "...##...", "...##...", "...##..."],
        'e' => &["......", "......", "......", ".####.", "##..##", "##..##", "######", "##....", "##....", "##..##", ".####."],
        'r' => &["......", "......", "......", "##.###", "####..", "###...", "##....", "##....", "##....", "##....", "##...."],
        'm' => &["........", "........", "........", "#######.", "##.##.##", "##.##.##", "##.##.##", "##.##.##", "##.##.##", "##.##.##", "##.##.##"],
        _ => &[],
    }
}

fn wordmark_size(text: &str) -> (i32, i32) {
    let w: i32 = text.chars().map(|c| glyph(c).first().map(|r| r.len()).unwrap_or(0) as i32 + 1).sum::<i32>() - 1;
    (w.max(0), 11)
}

/// Draws the wordmark at logical scale `s` (each glyph pixel = s×s): ink outline, brass drop shadow,
/// and a fill graded from paper (top) to brass (bottom).
fn draw_wordmark(img: &mut RgbaImage, x: i32, y: i32, text: &str, s: i32) {
    let mut mask: Vec<(i32, i32)> = Vec::new();
    let mut cx = 0;
    for ch in text.chars() {
        let rows = glyph(ch);
        for (ry, row) in rows.iter().enumerate() {
            for (rx, b) in row.bytes().enumerate() {
                if b == b'#' {
                    mask.push((cx + rx as i32, ry as i32));
                }
            }
        }
        cx += rows.first().map(|r| r.len()).unwrap_or(0) as i32 + 1;
    }
    let block = |img: &mut RgbaImage, gx: i32, gy: i32, dx: i32, dy: i32, c: Rgb| {
        for yy in 0..s {
            for xx in 0..s {
                put(img, x + gx * s + dx + xx, y + gy * s + dy + yy, c);
            }
        }
    };
    // Outline (1 output pixel around every glyph block, plus the shadow side).
    for &(gx, gy) in &mask {
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (1, -1), (-1, 1), (2, 2), (1, 2), (2, 1)] {
            block(img, gx, gy, dx, dy, INK);
        }
    }
    for &(gx, gy) in &mask {
        block(img, gx, gy, 1, 1, BRASS_DEEP);
    }
    for &(gx, gy) in &mask {
        let t = (gy as f32 / 10.0).powf(1.3);
        for yy in 0..s {
            let tt = (t + yy as f32 / (11.0 * s as f32)).min(1.0);
            let c = mix(PAPER, BRASS, tt);
            for xx in 0..s {
                put(img, x + gx * s + xx, y + gy * s + yy, c);
            }
        }
    }
}

// ---------------------------------------------------------------- banner

/// Title banner of exactly `w × h` output pixels.
pub fn render_banner(w: u32, h: u32) -> RgbaImage {
    let (w, h) = (w.max(1), h.max(1));
    // Internal canvas ~56 px tall, upscaled by an integer factor and cropped to the exact size.
    let scale = (h / 56).max(1);
    let iw = w.div_ceil(scale) as i32;
    let ih = h.div_ceil(scale) as i32;
    let mut img = RgbaImage::new(iw as u32, ih as u32);
    let (wf, hf) = (iw as f32, ih as f32);
    let hy = (hf * 0.70) as i32; // horizon
    let mid = iw / 2;

    // Sky: dithered gradient bands toward a warm horizon, faint stars high up.
    for y in 0..ih {
        let t = (y as f32 / hy.max(1) as f32).min(1.0);
        let k = SKY.iter().rposition(|(p, _)| *p <= t).unwrap_or(0).min(SKY.len() - 2);
        let (p0, c0) = SKY[k];
        let (p1, c1) = SKY[k + 1];
        let local = ((t - p0) / (p1 - p0)).clamp(0.0, 1.0);
        for x in 0..iw {
            put(&mut img, x, y, if dither(x, y, local) { c1 } else { c0 });
            if (y as f32) < hf * 0.3 && hash01(x, y, 5) > 0.997 {
                put(&mut img, x, y, mix(c0, PAPER, 0.55));
            }
        }
    }

    // Sun rising behind the emblem, with a dithered halo.
    let (sx, sy, sr) = (mid as f32, hy as f32 - 1.0, hf * 0.2);
    for y in 0..hy + 2 {
        for x in 0..iw {
            let d = ((x as f32 - sx).powi(2) + ((y as f32 - sy) * 1.1).powi(2)).sqrt();
            if d <= sr {
                put(&mut img, x, y, if d > sr - 1.5 { [0xF0, 0xCC, 0x7C] } else { [0xF6, 0xE2, 0xA8] });
            } else if d <= sr * 2.4 {
                let a = 1.0 - (d - sr) / (sr * 1.4);
                if dither(x, y, a * 0.85) {
                    if let Some(c) = get(&img, x, y) {
                        put(&mut img, x, y, mix(c, [0xE8, 0xB8, 0x60], 0.5));
                    }
                }
            }
        }
    }

    // Hill layers with atmospheric perspective.
    let ridge = |x: f32, base: f32, a1: f32, f1: f32, a2: f32, f2: f32, p: f32| {
        base + a1 * (x * f1 + p).sin() + a2 * (x * f2 + p * 1.7).sin()
    };
    let far = |x: f32| ridge(x, hy as f32 - 4.0, 4.0, 0.031, 2.0, 0.087, 0.4);
    let midl = |x: f32| ridge(x, hy as f32 + 3.0, 3.0, 0.046, 1.5, 0.13, 2.1);
    let near = |x: f32| ridge(x, hf - 11.0, 1.6, 0.037, 1.0, 0.11, 4.3);
    for x in 0..iw {
        let xf = x as f32;
        for (top, col) in [(far(xf), HILL_FAR), (midl(xf), HILL_MID), (near(xf), RIDGE), (hf - 4.0, GROUND)] {
            for y in (top.round() as i32).max(0)..ih {
                put(&mut img, x, y, col);
            }
        }
        // Dithered haze where the far hills meet the glowing horizon.
        let ft = far(xf).round() as i32;
        for y in ft..(ft + 3).min(ih) {
            if dither(x, y, 0.5 - (y - ft) as f32 * 0.17) {
                put(&mut img, x, y, mix(HILL_FAR, SKY[4].1, 0.35));
            }
        }
        // Grass tufts on the foreground.
        if hash01(x, 7, 9) > 0.86 {
            put(&mut img, x, ih - 5, GROUND);
        }
    }

    // Two drifting smoke columns from the battlefield.
    for (off, seed) in [(-1.0f32, 1u32), (1.0, 2)] {
        let bx = mid as f32 + off * (hf * 2.6).max(wf * 0.22);
        let by = midl(bx);
        for i in 0..28 {
            let t = i as f32 / 28.0;
            let cy = by - t * hf * 0.55;
            let cx = bx + t * t * hf * 0.5 + (t * 9.0 + seed as f32).sin() * 1.5;
            let rad = 1.5 + t * 4.0;
            for y in (cy - rad) as i32..=(cy + rad) as i32 {
                for x in (cx - rad) as i32..=(cx + rad) as i32 {
                    let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                    if d <= rad && dither(x, y, (1.0 - t) * 0.8 * (1.0 - d / (rad + 0.5))) {
                        if let Some(c) = get(&img, x, y) {
                            put(&mut img, x, y, mix(c, SMOKE, 0.55));
                        }
                    }
                }
            }
        }
    }

    // Logo group geometry (drawn last, but the procession must clear it).
    let s = if hf >= 48.0 { 2 } else { 1 };
    let (tw, th) = wordmark_size("BlitzTerm");
    let (tw, th) = (tw * s, th * s);
    let er = th as f32 * 0.74;
    let gap = (th / 3).max(3);
    let group_w = (er * 2.0) as i32 + gap + tw;

    // Procession across the eras on the near ridge, both columns marching toward the centre.
    let ground_at = |x: i32| near(x as f32).round() as i32;
    // Columns flank the emblem: spacing follows the canvas height so they stay a tight procession.
    let step = hf * 0.62;
    let left: [(&[&str], f32); 4] = [(LEGIONARY, 4.0), (CAVALRY, 3.0), (CANNON, 2.0), (FLAG_BEARER, 1.15)];
    let right: [(&[&str], f32); 4] = [(FLAG_BEARER, 1.15), (TANK, 2.1), (WALKER, 3.2), (RIFLEMAN, 4.1)];
    let lead = group_w as f32 / 2.0 + hf * 0.35;
    for (sprite, k) in left {
        let cx = (mid as f32 - lead - (k - 1.0) * step) as i32;
        let (x, y) = place_on_ridge(&mut img, cx, ground_at(cx), sprite, false);
        if std::ptr::eq(sprite, CANNON) {
            put(&mut img, x + 14, y - 1, FLASH);
            put(&mut img, x + 15, y - 2, FLASH);
            put(&mut img, x + 14, y - 2, [0xFF, 0xE0, 0x90]);
        }
    }
    for (sprite, k) in right {
        let cx = (mid as f32 + lead + (k - 1.0) * step) as i32;
        let (x, y) = place_on_ridge(&mut img, cx, ground_at(cx), sprite, true);
        if std::ptr::eq(sprite, TANK) {
            put(&mut img, x - 1, y + 1, FLASH);
            put(&mut img, x - 2, y + 1, [0xFF, 0xE0, 0x90]);
            put(&mut img, x - 2, y, FLASH);
        }
    }
    stamp(&mut img, (mid as f32 + lead + step * 2.6) as i32, (hf * 0.14) as i32, PLANE, mix(INK, SKY[1].1, 0.3), true);

    // Centre: emblem + wordmark, centred as one group above the ridge.
    let gx = mid - group_w / 2;
    let gy = ((hf * 0.34) as i32 - th / 2).max(2);
    draw_emblem(&mut img, gx as f32 + er, gy as f32 + th as f32 / 2.0, er);
    draw_wordmark(&mut img, gx + (er * 2.0) as i32 + gap, gy, "BlitzTerm", s);

    // Upscale with crisp pixels and crop to the exact requested size.
    let big = image::imageops::resize(&img, iw as u32 * scale, ih as u32 * scale, FilterType::Nearest);
    image::imageops::crop_imm(&big, 0, 0, w, h).to_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_and_emblem_have_requested_sizes() {
        for (w, h) in [(1, 1), (320, 40), (961, 177), (2400, 240)] {
            assert_eq!(render_banner(w, h).dimensions(), (w, h));
        }
        assert_eq!(render_emblem(24, 20).dimensions(), (24, 20));
    }

    /// `BLITZ_PREVIEW_DIR=/tmp/x cargo test art_preview -- --ignored`
    #[test]
    #[ignore]
    fn art_preview() {
        let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
        render_banner(1600, 176).save(format!("{}/new_banner_wide.png", dir)).unwrap();
        render_banner(960, 144).save(format!("{}/new_banner_mid.png", dir)).unwrap();
        render_emblem(160, 140).save(format!("{}/emblem.png", dir)).unwrap();
    }
}
