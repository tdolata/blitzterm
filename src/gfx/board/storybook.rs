//! "Bajkowy" (storybook) style — placeholder that borrows the staff drawings until the
//! illustrated set is drawn.

use super::prim::C;
use super::staff::Staff;
use super::{HexEnv, Pencils, Style};
use crate::data::{CampaignTheme, TerrainType};
use crate::game::{GameState, Side, Unit};
use image::RgbaImage;

pub(super) struct Storybook;

impl Style for Storybook {
    fn table(&self) -> C {
        Staff.table()
    }
    fn base_of(&self, t: TerrainType, theme: CampaignTheme) -> C {
        Staff.base_of(t, theme)
    }
    fn paint_ground(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, env: &HexEnv) {
        Staff.paint_ground(img, cx, cy, r, env)
    }
    fn paint_unknown(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32) {
        Staff.paint_unknown(img, cx, cy, r)
    }
    fn fog(&self) -> (C, f32) {
        Staff.fog()
    }
    fn grid(&self) -> (C, f32) {
        Staff.grid()
    }
    fn pencils(&self) -> Pencils {
        Staff.pencils()
    }
    fn draw_counter(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, unit: &Unit, game: &GameState, other_layer: bool) {
        Staff.draw_counter(img, cx, cy, r, unit, game, other_layer)
    }
    fn draw_objective(&self, img: &mut RgbaImage, cx: i32, cy: i32, r: f32, owner: Option<Side>, victory: bool, deploy: bool) {
        Staff.draw_objective(img, cx, cy, r, owner, victory, deploy)
    }
}
