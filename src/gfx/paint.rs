//! Minimal RGBA painting helpers shared by the menu artwork (banner, illustration cards).

use image::{Rgba, RgbaImage};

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

pub(super) fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, col: [u8; 4]) {
    for yy in y..(y + h) {
        for xx in x..(x + w) {
            blend_px(img, xx, yy, col);
        }
    }
}
