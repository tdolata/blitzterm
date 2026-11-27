use super::hex_center_px;
use crate::app::App;
use crate::data::{CampaignTheme, TerrainType};
use crate::game::{GameState, Side};
use crate::hex::Hex;
use image::{Rgba, RgbaImage};

pub(super) fn pixel_terrain_rgb(t: TerrainType, theme: CampaignTheme) -> [u8; 3] {
    if theme == CampaignTheme::Space {
        return match t {
            TerrainType::Clear => [12, 16, 28],
            TerrainType::Forest => [24, 28, 38],
            TerrainType::Hill => [38, 24, 56],
            TerrainType::Mountain => [34, 36, 44],
            TerrainType::Town => [24, 34, 52],
            TerrainType::City => [30, 40, 62],
            TerrainType::Fort => [46, 28, 52],
            TerrainType::River => [30, 18, 42],
            TerrainType::Bridge => [20, 42, 60],
            TerrainType::Swamp => [22, 42, 48],
            TerrainType::Road => [18, 28, 46],
            TerrainType::Water => [6, 8, 16],
            TerrainType::Airfield => [36, 46, 62],
        };
    }
    if theme == CampaignTheme::Desert {
        return match t {
            TerrainType::Clear => [196, 166, 112],
            TerrainType::Forest => [86, 128, 66],
            TerrainType::Hill => [174, 134, 82],
            TerrainType::Mountain => [146, 98, 72],
            TerrainType::Town => [182, 146, 102],
            TerrainType::City => [194, 158, 114],
            TerrainType::Fort => [148, 112, 92],
            TerrainType::River => [46, 118, 174],
            TerrainType::Bridge => [164, 132, 86],
            TerrainType::Swamp => [124, 138, 104],
            TerrainType::Road => [176, 146, 98],
            TerrainType::Water => [26, 86, 152],
            TerrainType::Airfield => [168, 152, 118],
        };
    }
    match t {
        TerrainType::Clear => [82, 126, 68],
        TerrainType::Forest => [46, 94, 48],
        TerrainType::Hill => [136, 118, 72],
        TerrainType::Mountain => [118, 120, 130],
        TerrainType::Town => [146, 122, 88],
        TerrainType::City => [154, 132, 102],
        TerrainType::Fort => [116, 98, 108],
        TerrainType::River => [44, 104, 172],
        TerrainType::Bridge => [128, 108, 76],
        TerrainType::Swamp => [58, 102, 92],
        TerrainType::Road => [144, 128, 92],
        TerrainType::Water => [30, 76, 146],
        TerrainType::Airfield => [116, 126, 112],
    }
}

pub(super) fn hex_vertices(cx: i32, cy: i32, r: f32) -> [(f32, f32); 6] {
    let mut pts = [(0.0, 0.0); 6];
    for (i, pt) in pts.iter_mut().enumerate() {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_3;
        *pt = (cx as f32 + r * angle.cos(), cy as f32 + r * angle.sin());
    }
    pts
}

pub(super) fn inside_flat_hex(dx: f32, dy: f32, r: f32) -> bool {
    let ax = dx.abs();
    let ay = dy.abs();
    let h = r * 0.866_025_4;
    if ay > h || ax > r {
        return false;
    }
    (0.866_025_4 * ax + 0.5 * ay) <= h
}

pub(super) fn fill_hex(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, base: [u8; 3], hex: Hex, fog: bool) {
    let min_x = (cx - r.ceil() as i32).max(0);
    let max_x = (cx + r.ceil() as i32).min(img.width() as i32 - 1);
    let min_y = (cy - r.ceil() as i32).max(0);
    let max_y = (cy + r.ceil() as i32).min(img.height() as i32 - 1);

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if inside_flat_hex((x - cx) as f32, (y - cy) as f32, r) {
                let n = ((x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ hex.col) as u32)
                    .wrapping_mul(2_654_435_761);
                let delta = if fog {
                    if (x + y) % 6 == 0 { 5 } else { 0 }
                } else {
                    ((n >> 24) % 11) as i16 - 5
                };
                let c = Rgba([
                    (base[0] as i16 + delta).clamp(0, 255) as u8,
                    (base[1] as i16 + delta).clamp(0, 255) as u8,
                    (base[2] as i16 + delta).clamp(0, 255) as u8,
                    255,
                ]);
                img.put_pixel(x as u32, y as u32, c);
            }
        }
    }
}

pub(super) fn tint_hex(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, tint: [u8; 4]) {
    let min_x = (cx - r.ceil() as i32).max(0);
    let max_x = (cx + r.ceil() as i32).min(img.width() as i32 - 1);
    let min_y = (cy - r.ceil() as i32).max(0);
    let max_y = (cy + r.ceil() as i32).min(img.height() as i32 - 1);
    let a = tint[3] as f32 / 255.0;
    let inv = 1.0 - a;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if inside_flat_hex((x - cx) as f32, (y - cy) as f32, r) {
                let p = img.get_pixel(x as u32, y as u32);
                img.put_pixel(
                    x as u32,
                    y as u32,
                    Rgba([
                        (p[0] as f32 * inv + tint[0] as f32 * a) as u8,
                        (p[1] as f32 * inv + tint[1] as f32 * a) as u8,
                        (p[2] as f32 * inv + tint[2] as f32 * a) as u8,
                        255,
                    ]),
                );
            }
        }
    }
}

pub(super) fn blend_px(img: &mut RgbaImage, x: i32, y: i32, col: [u8; 4]) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    if col[3] == 255 {
        img.put_pixel(x as u32, y as u32, Rgba(col));
        return;
    }
    let a = col[3] as f32 / 255.0;
    let inv = 1.0 - a;
    let p = img.get_pixel(x as u32, y as u32);
    img.put_pixel(
        x as u32,
        y as u32,
        Rgba([
            (p[0] as f32 * inv + col[0] as f32 * a) as u8,
            (p[1] as f32 * inv + col[1] as f32 * a) as u8,
            (p[2] as f32 * inv + col[2] as f32 * a) as u8,
            255,
        ]),
    );
}

pub(super) fn draw_line(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, col: [u8; 4], thick: i32) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let steps = dx.max(dy).max(1);
    let r = thick / 2;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (x0 as f32 + (x1 - x0) as f32 * t).round() as i32;
        let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as i32;
        for oy in -r..=r {
            for ox in -r..=r {
                if ox * ox + oy * oy <= r * r + 1 {
                    blend_px(img, x + ox, y + oy, col);
                }
            }
        }
    }
}

pub(super) fn draw_hex_outline(img: &mut RgbaImage, cx: i32, cy: i32, r: f32, col: [u8; 4], thick: i32) {
    let pts = hex_vertices(cx, cy, r);
    for i in 0..6 {
        let a = pts[i];
        let b = pts[(i + 1) % 6];
        draw_line(
            img,
            a.0.round() as i32,
            a.1.round() as i32,
            b.0.round() as i32,
            b.1.round() as i32,
            col,
            thick,
        );
    }
}

pub(super) fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, col: [u8; 4]) {
    for yy in y..(y + h) {
        for xx in x..(x + w) {
            blend_px(img, xx, yy, col);
        }
    }
}

pub(super) fn fill_circle(img: &mut RgbaImage, cx: i32, cy: i32, r: i32, col: [u8; 4]) {
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                blend_px(img, cx + dx, cy + dy, col);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_pixel_connections(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    hex: Hex,
    app: &App,
    game: &GameState,
    terrain: TerrainType,
    visible: bool,
    zoom: f32,
) {
    let is_water = matches!(terrain, TerrainType::River | TerrainType::Water | TerrainType::Bridge);
    let is_road = matches!(
        terrain,
        TerrainType::Road | TerrainType::Bridge | TerrainType::Town | TerrainType::City
    );
    if !is_water && !is_road {
        return;
    }

    let dim = if visible { 1.0 } else { 0.5 };
    let theme = game.active_theme();
    let is_space = theme == CampaignTheme::Space;
    let is_desert = theme == CampaignTheme::Desert;
    let river_bank_col = if is_space {
        [(110.0 * dim) as u8, (35.0 * dim) as u8, (72.0 * dim) as u8, 170]
    } else if is_desert {
        [(132.0 * dim) as u8, (112.0 * dim) as u8, (76.0 * dim) as u8, 220]
    } else {
        [(28.0 * dim) as u8, (78.0 * dim) as u8, (140.0 * dim) as u8, 230]
    };
    let river_col = if is_space {
        [(155.0 * dim) as u8, (58.0 * dim) as u8, (102.0 * dim) as u8, 210]
    } else {
        [(46.0 * dim) as u8, (124.0 * dim) as u8, (204.0 * dim) as u8, 255]
    };
    let road_edge_col = if is_desert {
        [(136.0 * dim) as u8, (106.0 * dim) as u8, (64.0 * dim) as u8, 200]
    } else {
        [(112.0 * dim) as u8, (96.0 * dim) as u8, (64.0 * dim) as u8, 210]
    };
    let road_col = if is_space {
        [(65.0 * dim) as u8, (175.0 * dim) as u8, (225.0 * dim) as u8, 125]
    } else if is_desert {
        [(198.0 * dim) as u8, (168.0 * dim) as u8, (118.0 * dim) as u8, 240]
    } else {
        [(176.0 * dim) as u8, (154.0 * dim) as u8, (108.0 * dim) as u8, 245]
    };
    let rw = (7.0 * zoom).round().max(4.0) as i32;
    let rdw = (4.0 * zoom).round().max(2.0) as i32;

    for nb in hex.neighbors() {
        if !game.in_bounds(nb) || !game.is_explored_by_player(nb) {
            continue;
        }
        let nt = game.terrain_at(nb);
        let (nx, ny) = hex_center_px(nb.col - app.camera_col, nb.row - app.camera_row, nb.col, zoom);
        let mx = (cx + nx) / 2;
        let my = (cy + ny) / 2;

        if is_water && matches!(nt, TerrainType::River | TerrainType::Water | TerrainType::Bridge) {
            draw_line(img, cx, cy, mx, my, river_bank_col, rw + 2);
            draw_line(img, cx, cy, mx, my, river_col, rw);
        }
        if is_road
            && matches!(
                nt,
                TerrainType::Road | TerrainType::Bridge | TerrainType::Town | TerrainType::City
            )
        {
            if is_space {
                // Subtle dashed navigation vector in space
                let steps = ((mx - cx).abs().max((my - cy).abs())).max(1);
                for i in (0..=steps).step_by(4) {
                    let t = i as f32 / steps as f32;
                    let px = (cx as f32 + (mx - cx) as f32 * t).round() as i32;
                    let py = (cy as f32 + (my - cy) as f32 * t).round() as i32;
                    fill_rect(img, px, py, 2, 2, road_col);
                }
            } else {
                draw_line(img, cx, cy, mx, my, road_edge_col, rdw + 2);
                draw_line(img, cx, cy, mx, my, road_col, rdw);
            }
        }
    }
}

pub(super) fn sc(val: i32, zoom: f32) -> i32 {
    (val as f32 * zoom).round() as i32
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_terrain_art(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    terrain: TerrainType,
    theme: CampaignTheme,
    visible: bool,
    hex: Hex,
    zoom: f32,
) {
    let d = |c: [u8; 3]| -> [u8; 4] {
        if visible {
            [c[0], c[1], c[2], 255]
        } else {
            [c[0] / 2, c[1] / 2, c[2] / 2, 255]
        }
    };

    if theme == CampaignTheme::Space {
        // Subtle deterministic background stars in every explored space hex
        let seed = (hex.col.wrapping_mul(37) ^ hex.row.wrapping_mul(91)).abs();
        let stars = [
            (((seed * 13) % 24) - 12, ((seed * 7) % 18) - 9, [215, 228, 255]),
            (((seed * 29 + 5) % 24) - 12, ((seed * 17 + 3) % 18) - 9, [160, 195, 245]),
            (((seed * 43 + 11) % 22) - 11, ((seed * 23 + 7) % 16) - 8, [255, 232, 185]),
        ];
        for (sx, sy, col) in stars {
            fill_rect(img, cx + sc(sx, zoom), cy + sc(sy, zoom), 1, 1, d(col));
        }

        match terrain {
            TerrainType::Forest => {
                // Asteroid belt: irregular rocky asteroids with sunlit highlights
                let rocks = [(-9, -4, 4), (7, -5, 5), (-3, 6, 4), (9, 5, 3)];
                for (ox, oy, r) in rocks {
                    let rx = cx + sc(ox, zoom) + ((hex.col + oy) % 2);
                    let ry = cy + sc(oy, zoom);
                    fill_circle(img, rx, ry, sc(r, zoom).max(2), d([94, 88, 84]));
                    fill_circle(img, rx - 1, ry - 1, sc(r - 1, zoom).max(1), d([148, 140, 134]));
                }
            }
            TerrainType::Hill => {
                // Ion / Dust Nebula: glowing violet-blue wisps
                fill_circle(img, cx - sc(6, zoom), cy - sc(2, zoom), sc(8, zoom).max(4), d([86, 52, 132]));
                fill_circle(img, cx + sc(6, zoom), cy + sc(3, zoom), sc(7, zoom).max(4), d([64, 78, 146]));
                fill_circle(img, cx, cy, sc(5, zoom).max(3), d([128, 84, 182]));
            }
            TerrainType::Mountain => {
                // Large planetoid / impassable debris moon
                fill_circle(img, cx, cy, sc(11, zoom).max(7), d([98, 92, 96]));
                fill_circle(img, cx - sc(3, zoom), cy - sc(3, zoom), sc(7, zoom).max(4), d([136, 130, 134]));
                fill_circle(img, cx + sc(3, zoom), cy + sc(2, zoom), sc(3, zoom).max(2), d([64, 60, 66]));
            }
            TerrainType::Town | TerrainType::City => {
                // Orbital Station / Colony Hub with solar arrays (City also has planet arc)
                if terrain == TerrainType::City {
                    fill_circle(img, cx - sc(4, zoom), cy + sc(2, zoom), sc(9, zoom).max(6), d([58, 108, 168]));
                    fill_circle(img, cx - sc(6, zoom), cy, sc(5, zoom).max(3), d([104, 168, 224]));
                }
                fill_rect(img, cx - sc(11, zoom), cy - sc(2, zoom), sc(22, zoom), sc(4, zoom).max(2), d([68, 132, 196]));
                fill_rect(img, cx - sc(4, zoom), cy - sc(5, zoom), sc(8, zoom).max(5), sc(10, zoom).max(6), d([188, 198, 214]));
                fill_rect(img, cx - sc(1, zoom), cy - sc(1, zoom), sc(3, zoom).max(2), sc(3, zoom).max(2), d([95, 235, 255]));
            }
            TerrainType::Fort => {
                // Orbital Railgun Defense Platform
                fill_rect(img, cx - sc(10, zoom), cy - sc(6, zoom), sc(20, zoom), sc(12, zoom), d([84, 92, 110]));
                fill_rect(img, cx - sc(6, zoom), cy - sc(4, zoom), sc(12, zoom), sc(8, zoom), d([142, 152, 172]));
                fill_rect(img, cx - sc(2, zoom), cy - sc(2, zoom), sc(4, zoom).max(3), sc(4, zoom).max(3), d([95, 235, 255]));
            }
            TerrainType::Bridge => {
                // Safe transit gate / navigation beacon
                fill_rect(img, cx - sc(8, zoom), cy - sc(2, zoom), sc(16, zoom), sc(4, zoom).max(2), d([75, 205, 240]));
                fill_circle(img, cx, cy, sc(3, zoom).max(2), d([225, 250, 255]));
            }
            TerrainType::River => {
                // Minefield / radiation belt
                for (ox, oy) in [(-8, -3), (2, -4), (8, 2), (-4, 5)] {
                    fill_circle(img, cx + sc(ox, zoom), cy + sc(oy, zoom), sc(2, zoom).max(1), d([235, 82, 92]));
                }
            }
            TerrainType::Swamp => {
                // Sensor interference anomaly
                draw_hex_outline(img, cx, cy, sc(9, zoom) as f32, d([75, 195, 205]), 1);
                fill_circle(img, cx, cy, sc(3, zoom).max(2), d([105, 225, 235]));
            }
            TerrainType::Road => {
                fill_circle(img, cx, cy, sc(2, zoom).max(2), d([85, 205, 245]));
            }
            TerrainType::Airfield => {
                fill_rect(img, cx - sc(12, zoom), cy - sc(3, zoom), sc(24, zoom), sc(6, zoom).max(4), d([78, 92, 118]));
                for ox in [-8, -2, 4] {
                    fill_rect(img, cx + sc(ox, zoom), cy, sc(4, zoom).max(2), sc(1, zoom).max(1), d([140, 235, 255]));
                }
            }
            TerrainType::Clear | TerrainType::Water => {}
        }
        return;
    }

    let is_desert = theme == CampaignTheme::Desert;
    let seed = (hex.col.wrapping_mul(73) ^ hex.row.wrapping_mul(151)).abs();

    match terrain {
        TerrainType::Forest => {
            if is_desert {
                // Desert oasis: small blue pool + palm trees with curved fronds
                fill_circle(img, cx, cy + sc(4, zoom), sc(5, zoom).max(3), d([46, 128, 178]));
                let palms = [(-8, -2), (7, -3), (-1, -5)];
                for (ox, oy) in palms {
                    let px = cx + sc(ox, zoom) + ((seed + ox) % 2);
                    let py = cy + sc(oy, zoom);
                    fill_rect(img, px - 1, py, sc(2, zoom).max(2), sc(6, zoom).max(4), d([118, 82, 46]));
                    fill_rect(img, px - sc(4, zoom), py - sc(1, zoom), sc(8, zoom).max(5), sc(2, zoom).max(2), d([58, 128, 52]));
                    fill_rect(img, px - sc(2, zoom), py - sc(3, zoom), sc(5, zoom).max(3), sc(2, zoom).max(2), d([82, 152, 66]));
                }
            } else {
                let trees = [(-10, -4), (8, -6), (-2, 6), (11, 5), (2, -2)];
                let count = if seed % 3 == 0 { 5 } else { 4 };
                for &(ox, oy) in &trees[..count] {
                    let tx = cx + sc(ox, zoom) + ((hex.col + oy) % 3) - 1;
                    let ty = cy + sc(oy, zoom) + ((hex.row + ox) % 2);
                    fill_rect(img, tx - 1, ty + sc(2, zoom), sc(2, zoom).max(2), sc(4, zoom).max(3), d([72, 48, 30]));
                    fill_circle(img, tx, ty - 1, sc(5, zoom).max(3), d([22, 68, 28]));
                    let canopy = if (seed + ox) % 2 == 0 { [48, 122, 46] } else { [38, 108, 42] };
                    fill_circle(img, tx - 1, ty - sc(3, zoom), sc(3, zoom).max(2), d(canopy));
                }
            }
        }
        TerrainType::Hill => {
            if is_desert {
                // Warm ochre sand dunes & wadi ridges
                fill_circle(img, cx - sc(5, zoom), cy + sc(3, zoom), sc(9, zoom).max(5), d([152, 112, 64]));
                fill_circle(img, cx + sc(6, zoom), cy + sc(4, zoom), sc(7, zoom).max(4), d([158, 118, 68]));
                fill_circle(img, cx - sc(6, zoom), cy + sc(1, zoom), sc(6, zoom).max(3), d([212, 174, 112]));
                fill_circle(img, cx + sc(5, zoom), cy + sc(2, zoom), sc(5, zoom).max(3), d([204, 166, 106]));
            } else {
                fill_circle(img, cx - sc(5, zoom), cy + sc(3, zoom), sc(9, zoom).max(5), d([114, 96, 56]));
                fill_circle(img, cx + sc(6, zoom), cy + sc(4, zoom), sc(7, zoom).max(4), d([118, 100, 60]));
                fill_circle(img, cx - sc(6, zoom), cy + sc(1, zoom), sc(6, zoom).max(3), d([164, 144, 92]));
                fill_circle(img, cx + sc(5, zoom), cy + sc(2, zoom), sc(5, zoom).max(3), d([158, 138, 88]));
            }
        }
        TerrainType::Mountain => {
            let h = sc(16, zoom).max(10);
            let rock_col = if is_desert { [134, 82, 58] } else { [98, 100, 112] };
            let cap_col = if is_desert { [176, 122, 86] } else { [228, 234, 244] };
            for dy in 0..h {
                fill_rect(img, cx - dy, cy - sc(10, zoom) + dy, dy * 2 + 1, 1, d(rock_col));
                if dy < h / 3 {
                    fill_rect(img, cx - dy / 2, cy - sc(10, zoom) + dy, dy + 1, 1, d(cap_col));
                }
            }
        }
        TerrainType::Town | TerrainType::City => {
            let count = if terrain == TerrainType::City { 4 } else { 2 };
            let spots = [(-10, -2), (4, -4), (-4, 6), (9, 5)];
            let wall_col = if is_desert { [218, 194, 148] } else { [210, 194, 164] };
            let roof_col = if is_desert { [176, 138, 88] } else { [168, 62, 48] };
            for &(ox, oy) in &spots[..count] {
                let bx = cx + sc(ox, zoom);
                let by = cy + sc(oy, zoom);
                fill_rect(img, bx - sc(4, zoom), by, sc(8, zoom).max(6), sc(6, zoom).max(5), d(wall_col));
                fill_rect(img, bx - sc(5, zoom), by - sc(3, zoom), sc(10, zoom).max(8), sc(3, zoom).max(2), d(roof_col));
                fill_rect(img, bx - 1, by + sc(2, zoom), sc(2, zoom).max(2), sc(3, zoom).max(2), d([72, 54, 42]));
            }
        }
        TerrainType::Fort => {
            fill_rect(img, cx - sc(12, zoom), cy - sc(8, zoom), sc(24, zoom), sc(16, zoom), d([98, 92, 102]));
            fill_rect(img, cx - sc(10, zoom), cy - sc(6, zoom), sc(20, zoom), sc(12, zoom), d([142, 134, 144]));
            for ox in [-12, -4, 4, 10] {
                fill_rect(img, cx + sc(ox, zoom), cy - sc(10, zoom), sc(4, zoom).max(3), sc(3, zoom).max(2), d([178, 170, 180]));
            }
        }
        TerrainType::Bridge => {
            fill_rect(img, cx - sc(12, zoom), cy - sc(4, zoom), sc(24, zoom), sc(8, zoom), d([156, 116, 66]));
            fill_rect(img, cx - sc(12, zoom), cy - sc(5, zoom), sc(24, zoom), sc(2, zoom).max(2), d([198, 162, 102]));
            fill_rect(img, cx - sc(12, zoom), cy + sc(4, zoom), sc(24, zoom), sc(2, zoom).max(2), d([110, 78, 42]));
        }
        TerrainType::River | TerrainType::Water => {
            for ox in [-9, 1, -4] {
                draw_line(
                    img,
                    cx + sc(ox, zoom),
                    cy - sc(3, zoom),
                    cx + sc(ox + 6, zoom),
                    cy - sc(3, zoom),
                    d([115, 195, 250]),
                    1,
                );
                draw_line(
                    img,
                    cx + sc(ox + 2, zoom),
                    cy + sc(4, zoom),
                    cx + sc(ox + 8, zoom),
                    cy + sc(4, zoom),
                    d([115, 195, 250]),
                    1,
                );
            }
        }
        TerrainType::Swamp => {
            fill_circle(img, cx - sc(6, zoom), cy + sc(2, zoom), sc(5, zoom).max(3), d([32, 76, 86]));
            fill_circle(img, cx + sc(6, zoom), cy - 1, sc(4, zoom).max(3), d([32, 76, 86]));
            for ox in [-8, 0, 7] {
                fill_rect(img, cx + sc(ox, zoom), cy - sc(4, zoom), sc(1, zoom).max(1), sc(6, zoom).max(4), d([98, 152, 82]));
            }
        }
        TerrainType::Road => {
            let dot_col = if is_desert { [198, 168, 118] } else { [182, 160, 112] };
            fill_circle(img, cx, cy, sc(2, zoom).max(2), d(dot_col));
        }
        TerrainType::Airfield => {
            // Concrete runway with dashed white centerline + small hangar
            fill_rect(img, cx - sc(13, zoom), cy - sc(3, zoom), sc(26, zoom), sc(6, zoom).max(4), d([86, 90, 96]));
            for ox in [-9, -2, 5] {
                fill_rect(img, cx + sc(ox, zoom), cy, sc(4, zoom).max(2), sc(1, zoom).max(1), d([235, 238, 245]));
            }
            fill_rect(img, cx - sc(6, zoom), cy - sc(9, zoom), sc(10, zoom).max(6), sc(5, zoom).max(3), d([164, 158, 146]));
        }
        TerrainType::Clear => {
            // Subtle organic micro-landscape details (grass tufts / desert sand ripples & pebbles)
            let ox1 = ((seed % 15) - 7) as i32;
            let oy1 = (((seed / 7) % 11) - 5) as i32;
            let ox2 = (((seed / 13) % 15) - 7) as i32;
            let oy2 = (((seed / 19) % 11) - 5) as i32;
            if is_desert {
                draw_line(
                    img,
                    cx + sc(ox1 - 4, zoom),
                    cy + sc(oy1, zoom),
                    cx + sc(ox1 + 4, zoom),
                    cy + sc(oy1, zoom),
                    d([212, 182, 126]),
                    1,
                );
                if seed % 3 == 0 {
                    fill_rect(img, cx + sc(ox2, zoom), cy + sc(oy2, zoom), sc(2, zoom).max(2), sc(2, zoom).max(1), d([152, 118, 78]));
                }
            } else {
                fill_rect(img, cx + sc(ox1, zoom), cy + sc(oy1, zoom), sc(2, zoom).max(1), sc(2, zoom).max(2), d([64, 108, 54]));
                fill_rect(img, cx + sc(ox1 + 2, zoom), cy + sc(oy1 + 1, zoom), sc(2, zoom).max(1), sc(2, zoom).max(1), d([98, 142, 78]));
                if seed % 4 == 0 {
                    fill_rect(img, cx + sc(ox2, zoom), cy + sc(oy2, zoom), sc(2, zoom).max(2), sc(1, zoom).max(1), d([116, 120, 112]));
                }
            }
        }
    }
}

pub(super) fn draw_objective_marker(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    owner: Option<Side>,
    is_victory: bool,
    is_deploy: bool,
    zoom: f32,
) {
    let col = match owner {
        Some(Side::Player) => [95, 185, 255, 255],
        Some(Side::Enemy) => [255, 90, 90, 255],
        None => [240, 240, 240, 255],
    };
    let s = zoom.round().clamp(1.0, 2.0) as i32;
    if is_victory {
        fill_rect(img, cx - s, cy - 4 * s, 3 * s, 9 * s, [255, 220, 65, 255]);
        fill_rect(img, cx - 4 * s, cy - s, 9 * s, 3 * s, [255, 220, 65, 255]);
        fill_rect(img, cx - 2 * s, cy - 2 * s, 5 * s, 5 * s, col);
    }
    if is_deploy {
        let dx = if is_victory { cx + 9 * s } else { cx };
        fill_rect(img, dx - s, cy - 3 * s, 3 * s, 7 * s, col);
        fill_rect(img, dx - 3 * s, cy - s, 7 * s, 3 * s, col);
    }
}

