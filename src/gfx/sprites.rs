use super::terrain::{blend_px, fill_circle, fill_rect, sc};
use crate::data::SpriteKind;
use crate::game::{GameState, Side};
use image::RgbaImage;

pub(super) fn draw_unit_counter(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    unit: &crate::game::Unit,
    game: &GameState,
    zoom: f32,
    has_other_layer: bool,
) {
    let ut = game.unit_type(&unit.type_id);
    let can_act = unit.side == Side::Player && game.unit_can_act(unit);

    let (top_col, bot_col) = if unit.side == Side::Player {
        let base: [u8; 3] = if unit.is_core {
            [24, 68, 156]
        } else {
            [44, 92, 128]
        };
        let top: [u8; 3] = if can_act {
            base
        } else {
            [base[0] / 2 + 12, base[1] / 2 + 12, base[2] / 2 + 16]
        };
        (
            [top[0], top[1], top[2], 255],
            [
                top[0].saturating_sub(14),
                top[1].saturating_sub(28),
                top[2].saturating_sub(42),
                255,
            ],
        )
    } else {
        ([156, 30, 38, 255], [96, 18, 22, 255])
    };

    // Larger, bolder counter proportional to zoom!
    let w = sc(40, zoom).max(32);
    let h = sc(30, zoom).max(24);
    let top_h = (h * 64) / 100;
    let bot_h = h - top_h;
    let x0 = cx - w / 2;
    let y0 = cy - h / 2 + sc(2, zoom);

    fill_rect(img, x0 + 2, y0 + 2, w, h, [0, 0, 0, 135]);
    fill_rect(img, x0, y0, w, top_h, top_col);
    fill_rect(img, x0, y0 + top_h, w, bot_h, bot_col);
    // Crisp bevel & divider (or bright cyan aura frame for command/support aura sources!)
    let is_aura_source = ut.aura_bonus > 0;
    let is_aura_buffed = !is_aura_source && game.aura_bonus_for(unit.id) > 0;
    if is_aura_source {
        let aura_col = [95, 235, 255, 255];
        fill_rect(img, x0, y0, w, 2, aura_col);
        fill_rect(img, x0, y0 + h - 2, w, 2, aura_col);
        fill_rect(img, x0, y0, 2, h, aura_col);
        fill_rect(img, x0 + w - 2, y0, 2, h, aura_col);
        fill_rect(img, x0 + 2, y0 + top_h, w - 4, 1, [12, 14, 20, 140]);
    } else {
        fill_rect(img, x0, y0, w, 1, [235, 240, 250, 185]);
        fill_rect(img, x0, y0, 1, h, [235, 240, 250, 155]);
        fill_rect(img, x0 + 1, y0 + top_h, w - 2, 1, [12, 14, 20, 140]);
        fill_rect(img, x0, y0 + h - 1, w, 1, [10, 12, 18, 225]);
        fill_rect(img, x0 + w - 1, y0, 1, h, [10, 12, 18, 225]);
    }

    // High-contrast handcrafted pixel-art unit subtype sprite with 1px dark outline
    let eff_ut = game.unit_effective_type(unit);
    draw_unit_sprite(img, cx, y0 + top_h / 2, eff_ut.resolved_sprite(), top_h - 2, w - 4);

    // Top-right cyan diamond indicator for aura sources (large) and buffed adjacent allies (small)
    if is_aura_source || is_aura_buffed {
        let ax = x0 + w - sc(5, zoom).max(4);
        let ay = y0 + sc(4, zoom).max(3);
        let r = if is_aura_source {
            if zoom >= 1.4 { 3 } else { 2 }
        } else {
            if zoom >= 1.5 { 2 } else { 1 }
        };
        let col = if is_aura_source {
            [115, 245, 255, 255]
        } else {
            [85, 215, 240, 235]
        };
        fill_rect(img, ax, ay - r, 1, 2 * r + 1, col);
        fill_rect(img, ax - r, ay, 2 * r + 1, 1, col);
        if is_aura_source && r >= 2 {
            fill_rect(img, ax - 1, ay - 1, 3, 3, [235, 252, 255, 255]);
        }
    }

    // Top-left gold dual-layer badge if another unit shares this hex in the opposite (Ground/Air) layer
    if has_other_layer {
        let lx = x0 + sc(4, zoom).max(3);
        let ly = y0 + sc(4, zoom).max(3);
        let r = if zoom >= 1.4 { 3 } else { 2 };
        fill_rect(img, lx - r, ly - r, 2 * r + 1, 2 * r + 1, [20, 22, 30, 235]);
        fill_rect(img, lx - r + 1, ly - r + 1, 2 * r - 1, 2 * r - 1, [255, 228, 95, 255]);
    }

    // Strength digits in bottom-left (scaled 1x or 2x for crisp readability!)
    let str_col = if unit.strength <= 3 {
        [255, 105, 105, 255]
    } else if unit.side == Side::Player && unit.is_core {
        [255, 224, 92, 255]
    } else if unit.side == Side::Player {
        [205, 215, 225, 255]
    } else {
        [255, 255, 255, 255]
    };
    let font_scale = if zoom >= 1.25 { 2 } else { 1 };
    let num_y = y0 + top_h + (bot_h - 5 * font_scale).max(0) / 2;
    draw_number_3x5(img, x0 + sc(3, zoom), num_y, unit.strength, font_scale, str_col);

    // Dual action LEDs for player units: left = Move (green / magenta recon), right = Attack (red)
    let dot_r = if zoom >= 1.5 { 3 } else { 2 };
    let mid_bot_y = y0 + top_h + bot_h / 2;
    if unit.side == Side::Player {
        let (can_move, can_attack) = game.unit_action_flags(unit);
        if can_move {
            let move_col = if ut.has_recon_move() {
                [245, 95, 255, 255]
            } else {
                [80, 245, 115, 255]
            };
            let mx = x0 + (w * 48) / 100;
            fill_circle(img, mx, mid_bot_y, dot_r + 1, [12, 16, 24, 210]);
            fill_circle(img, mx, mid_bot_y, dot_r, move_col);
        }
        if can_attack {
            let ax = x0 + (w * 64) / 100;
            fill_circle(img, ax, mid_bot_y, dot_r + 1, [12, 16, 24, 210]);
            fill_circle(img, ax, mid_bot_y, dot_r, [255, 85, 85, 255]);
        }
    }

    // Color-coded veteran star
    let stars = unit.stars();
    if stars > 0 {
        let sc_col = match stars {
            1 => [205, 135, 75, 255],
            2 => [220, 230, 240, 255],
            3 => [255, 218, 65, 255],
            4 => [85, 235, 245, 255],
            _ => [235, 115, 255, 255],
        };
        let sx = x0 + (w * 82) / 100;
        let ss = if zoom >= 1.3 { 2 } else { 1 };
        fill_rect(img, sx - ss / 2, mid_bot_y - 2 * ss, ss.max(1), 5 * ss, sc_col);
        fill_rect(img, sx - 2 * ss, mid_bot_y - ss / 2, 5 * ss, ss.max(1), sc_col);
        fill_rect(img, sx - ss, mid_bot_y - ss, 3 * ss, 3 * ss, sc_col);
    }
}

/// Draws a handcrafted pixel-art unit subtype icon with crisp 1px dark outline and shading,
/// nearest-neighbor scaled to fit cleanly inside the counter's top badge area.
pub(super) fn draw_unit_sprite(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    kind: SpriteKind,
    max_h: i32,
    max_w: i32,
) {
    // Legend:
    // '.' transparent
    // 'K' dark outline          [14, 16, 24]
    // 'L' bright highlight      [252, 252, 255]
    // 'M' mid steel / silver    [198, 210, 226]
    // 'S' dark steel / slate    [92, 104, 122]
    // 'G' rich gold / brass     [252, 206, 62]
    // 'W' warm wood / bronze    [186, 120, 58]
    // 'D' dark wood / leather   [124, 76, 36]
    // 'R' crimson accent        [238, 62, 68]
    // 'C' cyan water / glass    [95, 215, 245]
    let sprite: &[&str] = match kind {
        // Volunteers / Militia (28x16): clean single diagonal musket with gleaming bayonet
        SpriteKind::MilitiaInfantry => &[
            "......................KKK...",
            ".....................KLLK...",
            "....................KLLMK...",
            "...................KMMK.....",
            "..................KMMK......",
            ".................KMMK.......",
            "................KMMK........",
            "...............KMMK.........",
            "..............KGGK..........",
            ".............KWWWK..........",
            "...........KKWWWK...........",
            ".........KKWWDDK............",
            ".......KKWDDDDK.............",
            "......KDDDDDDK..............",
            ".....KDDDDKKK...............",
            ".....KKKK...................",
        ],
        // Regular Line / Rifled Infantry: bold crossed bayoneted rifles
        SpriteKind::LineInfantry => &[
            ".KK..............KK.",
            "KLLK............KLLK",
            ".KLMK..........KMLK.",
            "..KMMK........KMMK..",
            "...KMMK......KMMK...",
            "....KMMK....KMMK....",
            ".....KMMK..KMMK.....",
            "......KMMKKMMK......",
            ".....KWWKKKKWWK.....",
            "....KWWWKKKKWWWK....",
            "...KWWWK....KWWWK...",
            "...KKKK......KKKK...",
        ],
        // Elite / Guard Infantry: imperial golden crown with crimson jewels
        SpriteKind::EliteGuard => &[
            ".........KK.........",
            "........KLLK........",
            "..KK....KGGK....KK..",
            ".KLLK...KGGK...KLLK.",
            ".KGGK..KGGGGK..KGGK.",
            "..KGGKKGGRRGGKKGGK..",
            "..KGGGGGGRRGGGGGGK..",
            "...KGGRGGRRGGRGGK...",
            "...KGGGGGGGGGGGGK...",
            "...KLLLLLLLLLLLLK...",
            "...KWWWWWWWWWWWWK...",
            "....KKKKKKKKKKKK....",
        ],
        // Skirmisher / Sharpshooter / Recon (28x16): true circular crosshair optic with 4 protruding N/S/E/W ticks
        SpriteKind::Skirmisher => &[
            ".............KK.............",
            "...........KKLLKK...........",
            ".........KKLLKKLLKK.........",
            "........KLLK.LL.KLLK........",
            ".......KLLK..KK..KLLK.......",
            "......KLLK...KK...KLLK......",
            ".....KKLLK...KK...KLLKK.....",
            "....KLLLLKKKKRRKKKKLLLLK....",
            "....KLLLLKKKKRRKKKKLLLLK....",
            ".....KKLLK...KK...KLLKK.....",
            "......KLLK...KK...KLLK......",
            ".......KLLK..KK..KLLK.......",
            "........KLLK.LL.KLLK........",
            ".........KKLLKKLLKK.........",
            "...........KKLLKK...........",
            ".............KK.............",
        ],
        // Light Cavalry (Hussars / Cossacks / Scouts): agile white horse head with brown mane
        SpriteKind::LightCavalry => &[
            "........KKKK........",
            ".......KLLKK........",
            "......KLLLLKK.......",
            ".....KLLKLLWWK......",
            "....KLLLLLLWWWK.....",
            "...KLLLLGLLLWWWK....",
            "...KLLKKGGLLLWWK....",
            "...KKK..KGGLLWWK....",
            "........KMMLLWWK....",
            ".......KMMMMLLWK....",
            "......KMMMMMMMMK....",
            "......KKKKKKKKKK....",
        ],
        // Lancer / Repeating Cavalry (28x16): agile horse head + long diagonal lance with crimson-white swallowtail pennant
        SpriteKind::LancerCavalry => &[
            "......................KKKK..",
            ".....................KLLLLK.",
            "....................KLLRRRK.",
            ".......KKKK........KLLRRRRK.",
            "......KLLKK.......KWWKRRKK..",
            ".....KLLLLKK.....KWWK.LLK...",
            "....KLLKLLWWK...KWWK..KK....",
            "...KLLLLLLWWWK.KWWK.........",
            "..KLLLLGLLLWWWKWWK..........",
            "..KLLKKGGLLLWWWWK...........",
            "..KKK..KGGLLWWWK............",
            ".......KMMLLWWK.............",
            "......KMMMMWWK..............",
            ".....KMMMMWWK...............",
            "....KWWMMMMK................",
            "....KKKKKKKK................",
        ],
        // Heavy Cavalry (28x16): sharp bucket great-helm with crisp black T-visor slit, silver shading & sweeping crimson-gold plume
        SpriteKind::HeavyCavalry => &[
            "..........KKKKKKK...........",
            "........KKRRRRRRGGK.........",
            ".......KRRRRRRRRGGGKK.......",
            "........KKKKGGGGGGKK........",
            ".......KKKKKKKKKKKKKK.......",
            "......KLLLLLLLLMMMMMMK......",
            "......KLLMMMMMMMMMMMMK......",
            "......KLLKKKKKKKKKKMMK......",
            "......KLLMMLLKKMMSSMMK......",
            "......KLLMMMLKKMMSSMMK......",
            "......KLLMMMLKKMMSSMMK......",
            "......KMMMMMLKKMMSSMMK......",
            ".......KMMMMMKKMMSSMK.......",
            "........KGGGGGGGGGGK........",
            ".........KKKKKKKKKK.........",
            "............................",
        ],
        // Field Artillery (28x16): slim straight brass cannon barrel with flared muzzle, long wooden trail & crisp spoked wheel
        SpriteKind::FieldArtillery => &[
            "............................",
            "............................",
            "......................KKKK..",
            ".........KKKKKKKKKKKKKGGGGK.",
            "........KGGLLLLLLLLLLLGGGGK.",
            ".......KGGGGGGGGGGGGGGLLLLK.",
            "........KKKKKKKKKKKKKKGGGGK.",
            ".......KWWKKKKWWKKKK..KKKK..",
            "......KWWKKWWLLLLWWKK.......",
            ".....KWWKKWLLKKKKLLWKK......",
            "....KWWKKWWKKGGGGKKWWK......",
            "...KWWKK.KWLLKKKKLLWK.......",
            "..KWWKK...KWWLLLLWWK........",
            "..KKKK.....KKKKKKKK.........",
            "............................",
            "............................",
        ],
        // Heavy Rifled / Siege Artillery (28x16): long straight steel siege barrel, angular gun shield, heavy trail & wheel
        SpriteKind::HeavyRifledArtillery => &[
            "............................",
            ".................KK.........",
            "................KMMK..KKKK..",
            "........KKKKKKKKKMMKKKLLLLK.",
            ".......KSSLLLLLLLMMLLLLLLLK.",
            "......KSSMMMMMMMMMMMMMMMMMK.",
            ".......KSSSSSSSSSMMKKKKKKK..",
            "......KWWKKKKWWKKMMK........",
            ".....KWWKKWWLLLLWWKK........",
            "....KWWKKWLLKKKKLLWKK..KK...",
            "...KWWKKWWKKGGGGKKWWKKMMMMK.",
            "..KWWKK.KWLLKKKKLLWK.KSSSSSK",
            ".KWWKK...KWWLLLLWWK...KKKKK.",
            ".KKKK.....KKKKKKKK..........",
            "............................",
            "............................",
        ],
        // Horse Artillery (28x16): compact slim brass field gun with trail & spoked wheel + horizontal white speed lines
        SpriteKind::HorseArtillery => &[
            "............................",
            "............................",
            ".......................KKK..",
            "..KKKKKK....KKKKKKKKKKKGGGK.",
            ".KLLLLLLK..KGGLLLLLLLLLGGGK.",
            "..KKKKKK...KGGGGGGGGGGGLLLK.",
            "....KKKK....KKKKKKKKKKKGGGK.",
            "...KLLLLK..KWWKKWWKK...KKK..",
            "....KKKK..KWWKWLLLLWK.......",
            "..KKKKKK.KWWKWLKKKKLWK......",
            ".KLLLLLLKWWKWWKGGGGKWWK.....",
            "..KKKKKK.KK.KWLKKKKLWK......",
            ".............KWLLLLWK.......",
            "..............KKKKKK........",
            "............................",
            "............................",
        ],
        // Wooden Gunboat (Timberclad / Cottonclad): tall smokestack, wooden brown hull & waves
        SpriteKind::Gunboat => &[
            "........KK..KK......",
            ".......KLLKKSSK.....",
            "........KK.KSSK.....",
            "......KKKKKKSSKK....",
            ".....KWWWWWWWWWWK...",
            "....KWWLLWWLLWWWWK..",
            ".KKKWWWWWWWWWWWWWWKK",
            "KWWWWWWWWWWWWWWWWWWK",
            ".KDDDDDDDDDDDDDDDDK.",
            "..KKKKKKKKKKKKKKKK..",
            ".CC..CCC..CCC..CCC..",
            "....................",
        ],
        // Casemate River Ironclad (USS Cairo / CSS Virginia): sloped armored grey casemate, twin stacks & ram bow
        SpriteKind::RiverIronclad => &[
            ".......KK..KK.......",
            "......KSSKKSSK......",
            "......KSSKKSSK......",
            "....KKKSSSSSSKKK....",
            "...KSSMMMMMMMMSSK...",
            "..KSSMMGGMMGGMMSSK..",
            ".KSSMMMMMMMMMMMMSSKK",
            "KLLSSSSSSSSSSSSSSLLK",
            ".KSSSSSSSSSSSSSSSSK.",
            "..KKKKKKKKKKKKKKKK..",
            ".CC..CCC..CCC..CCC..",
            "....................",
        ],
        // Turreted Monitor (USS Monitor): iconic ultra-low flat deck + central round revolving turret & cannon
        SpriteKind::Monitor => &[
            "....................",
            "......KKKKKKKK......",
            ".....KLLLLLLLLK.....",
            ".....KMMMMMMMMKKKKK.",
            ".....KMMMMGGGGGGGGK.",
            ".....KMMMMMMMMKKKKK.",
            ".....KSSSSSSSSK.....",
            ".KKKKKKKKKKKKKKKKKK.",
            "KLLLLMMMMMMMMMMLLLLK",
            ".KKKKKKKKKKKKKKKKKK.",
            "CCC..CCC..CCC..CCC..",
            "....................",
        ],
        // Stone Fort / Redoubt / Farmstead: battlemented tower with arched gate
        SpriteKind::FortRedoubt => &[
            "..KKK...KKKK...KKK..",
            "..KLLK..KLLK..KLLK..",
            "..KLLKKKKLLKKKKLLK..",
            "..KLLLLLLLLLLLLLLK..",
            "..KMMKMMMMMMKMMMMK..",
            "..KMMMMMMMMMMMMMMK..",
            "..KMMMMKKKKKKMMMMK..",
            "..KMMMKSSSSSSKMMMK..",
            "..KMMMKSSSSSSKMMMK..",
            "..KMMMKSSSSSSKMMMK..",
            "..KSSSKSSSSSSKSSSK..",
            "..KKKKKKKKKKKKKKKK..",
        ],
        // Coastal / Siege Fort Battery (range 2): heavy bastion with protruding brass/steel siege cannon
        SpriteKind::CoastalBattery => &[
            "..........KKKKKKKK..",
            "..KKK...KKGGGGGGGGK.",
            "..KLLK..KGGLLLLGGGKK",
            "..KLLKKKKGGGGGGGGKK.",
            "..KLLLLLLLLKKKKKK...",
            "..KMMMMMMMMMMMMMK...",
            "..KMMMMKKKKKMMMMK...",
            "..KMMMKSSSSSKMMMK...",
            "..KMMMKSSSSSKMMMK...",
            "..KSSSKSSSSSKSSSK...",
            "..KKKKKKKKKKKKKKK...",
            "....................",
        ],
        // Armored Tank (future WW1/WW2 campaigns)
        SpriteKind::Tank => &[
            "....................",
            "......KKKKKK........",
            ".....KLLLLLLKKKKKKKK",
            "....KLLMMMMMGGGGGGGK",
            "....KMMMMMMMKKKKKKKK",
            "..KKKLLLLLLLLLKKK...",
            ".KLLMMMMMMMMMMMMMK..",
            ".KMMMMMMMMMMMMMMMK..",
            ".KSSKKKKKKKKKKKKSSK.",
            ".KSKGKGGKGGKGGKGKSK.",
            "..KKKKKKKKKKKKKKKK..",
            "....................",
        ],
        // Ancient Heavy Shield Infantry (28x16): tall crested scutum shield + crossed spears with steel points
        SpriteKind::ShieldInfantry => &[
            "...KK..................KK...",
            "..KLLK................KLLK..",
            "..KLMK...KKKKKKKKKK...KMLK..",
            "...KWWK.KGGGGGGGGGGK.KWWK...",
            "....KWWKGGRRRRRRRRGGKWWK....",
            ".....KWKGGRGLLLLGRGGKWK.....",
            "......KKGGRLGGGGLRGGKK......",
            ".......KGGRGGLLGGRGGK.......",
            ".......KGGRGLLLLGRGGK.......",
            ".......KGGRRRRRRRRGGK.......",
            ".......KGGGRRRRRRGGGK.......",
            "......KWWGGGGGGGGGGWWK......",
            ".....KWWKGGGGGGGGGGKWWK.....",
            "....KWWK..KKKKKKKK..KWWK....",
            "....KKK..............KKK....",
            "............................",
        ],
        // Ancient Archers / Slingers (28x16): classic ')' recurve bow with taut string on left & sharp triangular arrowhead
        SpriteKind::ArcherSkirmisher => &[
            "......KKKK..................",
            ".....KGGGGKK................",
            ".....KK..KWWKK..............",
            "......L....KWWKK............",
            "......L......KWWK...........",
            ".....KL.......KWWK...KK.....",
            "...KRRK........KWWK..KLLK...",
            "..KRRRRKKKKKKKKKWWKKKKMLLLK.",
            "..KRRRRKKKKKKKKKWWKKKKMLLLK.",
            "...KRRK........KWWK..KLLK...",
            ".....KL.......KWWK...KK.....",
            "......L......KWWK...........",
            "......L....KWWKK............",
            ".....KK..KWWKK..............",
            ".....KGGGGKK................",
            "......KKKK..................",
        ],
        // War Elephant (28x16): unmistakable elephant profile with long curved trunk, white tusks, big ear & howdah tower
        SpriteKind::WarElephant => &[
            "...........KK..KK..KK.......",
            "..........KWWKKWWKKWWK......",
            "..........KWWGGGGGGWWK......",
            ".....KKKKKKWWWWWWWWWWKK.....",
            "....KMMMMMMKKKKKKKKKKKKK....",
            "...KMMKMMSSKGGGGGGGGGGMMK...",
            "..KMMMMMSSSKGGRRRRRRGGMMMK..",
            "..KMMMMKSSSKGGRGGGGGRGMMMK..",
            ".KMMKKK.KKK.KGGGGGGGGKMMMK..",
            ".KMMK.KLLK...KMMMMMMMMMMK.K.",
            ".KMMKLLKK....KMMKKKKKMMK..K.",
            ".KMMKK.......KMMK...KMMK....",
            "..KMMK.......KMMK...KMMK....",
            "...KMMK......KMMK...KMMK....",
            "...KKKK......KKKK...KKKK....",
            "............................",
        ],
        // Ancient War Galley / Quinquereme (28x16): tall square billowing sail on yardarm, bronze ram prow & diagonal oars
        SpriteKind::AncientGalley => &[
            "......KKKKKKKKKKKKKKKK......",
            ".....KWWLLLLLLLLLLLLWWK.....",
            "......KLLLLLLLLLLLLLLK......",
            "......KLLLLRRRRRRLLLLK......",
            "......KLLLLLLLLLLLLLLK......",
            "......KLLLLLLLLLLLLLLK......",
            ".......KKKKKKKKKKKKKK.......",
            "..KK.........KWWK.......KK..",
            ".KWWK........KWWK......KWWK.",
            "KGGGKKKKKKKKKWWWWKKKKKKWWWK.",
            "KGGGGWWWWWWWWWWWWWWWWWWWWWK.",
            ".KKKKDDDDDDDDDDDDDDDDDDDDKK.",
            "....KLK..KLK..KLK..KLK......",
            "...KLK..KLK..KLK..KLK.......",
            ".CCC..CCCC..CCCC..CCCC..CC..",
            "............................",
        ],
        // Ancient Catapult / Onager (28x16): throwing arm with stone boulder, torsion frame & spoked wheels
        SpriteKind::Catapult => &[
            "....KKKK....................",
            "...KLLLLK...................",
            "...KMMMMK...................",
            "....KKKK....................",
            ".....KWWK....KKKK...........",
            "......KWWK..KWWWWK..........",
            ".......KWWKKWWKKWWK.........",
            "........KWWWWK..KWWK........",
            ".........KWWK....KWWKKK.....",
            "....KKKKKKKKKKKKKKKKWWWK....",
            "...KWWWWWWWWWWWWWWWWWWWWK...",
            "..KWWKKWWWWWWWWWWWWWWKKWWK..",
            "..KWKGGKWWWWWWWWWWWWKGGKWK..",
            "..KWWKKWWWWWWWWWWWWWWKKWWK..",
            "...KKKK.KKKKKKKKKKKK.KKKK...",
            "............................",
        ],
        // Heavy Monster / Troll (28x16): distinct horned troll head with red eyes & tusks, broad hunched shoulders & raised spiked club
        SpriteKind::HeavyMonster => &[
            ".......KK......KK....KKKK...",
            "......KLLK....KLLK..KWWLWK..",
            "......KMMKKKKKKMMK.KWWWLWWK.",
            "......KEEEEEEEEEKK.KWWWWWKK.",
            "......KERRKEEKRRK..KWWLWWK..",
            "......KEKLKEEKLLK..KWWWWK...",
            "....KKKEEEEEEEEEKKKWWWK.....",
            "...KEEEEEEEEEEEEEEKWWK......",
            "..KEEEKMEEEEEEEEMKKWK.......",
            "..KEEK.KDDDDDDDDK.KK........",
            "..KKK..KDWWWWWWWK...........",
            ".......KEEEEKKEEEK..........",
            "......KEEEEK..KEEEK.........",
            "......KEEEK....KEEEK........",
            ".....KEEEEK....KEEEEK.......",
            ".....KKKKK......KKKKK.......",
        ],
        // Dwarven Battle Axe (28x16): gleaming double-headed bearded battleaxe with golden shaft
        SpriteKind::DwarfAxe => &[
            "......KK....KK....KK........",
            ".....KLLKK.KGGK.KKLLK.......",
            "....KLLLLKKGGGGKKLLLLK......",
            "...KLLMMMLKGGGGKLMMMLLK.....",
            "...KLLMMMMKGGGGKMMMMLLK.....",
            "...KLLMMSSKGGGGKSSMMLLK.....",
            "....KLLMMMKGGGGKMMMLLK......",
            ".....KLLKKKGGGGKKKLLK.......",
            "......KK...KGGK...KK........",
            "...........KWWK.............",
            "...........KWWK.............",
            "...........KGGK.............",
            "...........KWWK.............",
            "...........KWWK.............",
            "..........KGGGGK............",
            "..........KKKKKK............",
        ],
        // Arcane Staff / Light Wizard (28x16): long diagonal wooden staff with golden crook cradling glowing cyan orb
        SpriteKind::ArcaneStaff => &[
            "..................KKKK......",
            ".................KGGGGKK....",
            "................KGGCCLLGK...",
            "...............KGGCLLLLCGK..",
            "...............KGGCCLLCCGK..",
            "...............KGGGGCCGGK...",
            "..............KWWGGGGGGK....",
            ".............KWWK.KKKK......",
            "............KWWK............",
            "...........KWWK.............",
            "..........KGGK..............",
            ".........KWWK...............",
            "........KWWK................",
            ".......KWWK.................",
            "......KGGK..................",
            "......KKK...................",
        ],
        // Dark Wraith / Ringwraith (28x16): tall billowing pointed-hood cloak with bright steel highlights & angled silver sword
        SpriteKind::DarkWraith => &[
            "..........KKKK..............",
            ".........KLLLLK..........KK.",
            "........KLLMMLLK........KLLK",
            ".......KLMKKKKMLK......KLLMK",
            "......KLMKKRRKKMLK....KLLMK.",
            "......KLMKKRRKKMLK...KLLMK..",
            ".......KLMKKKKMLK...KLLMK...",
            "......KLLMMMMMMLLK.KLLMK....",
            ".....KLLMMMMMMMMLLKGGMK.....",
            "....KLLMMSSSSSSMMLLGGK......",
            "....KLMSSSSSSSSSSMLKK.......",
            "...KLLMSSSSSSSSSSMLLK.......",
            "...KLMSSSSSSSSSSSSMLK.......",
            "..KLLMSSKKSSSSKKSSMLLK......",
            "..KMMKKK..KKKK..KKKMMK......",
            "..KKKK............KKKK......",
        ],
        // Expanse-style Agile Corvette (28x16): ultra-sleek narrow needle/dart with single bright Epstein drive
        SpriteKind::SpaceCorvette => &[
            "............................",
            "............................",
            "............................",
            "............................",
            ".............KKKK...........",
            ".......KKKKKKMMMMKKKK.......",
            "..CCC.KSSMMMMMMMMMMMMKKKK...",
            "CLLLLCKSSMMGGGGMMMMMMMMMLLK.",
            "CLLLLCKSSMMGGGGMMMMMMMMMLLK.",
            "..CCC.KSSMMMMMMMMMMMMKKKK...",
            ".......KKKKKKMMMMKKKK.......",
            ".............KKKK...........",
            "............................",
            "............................",
            "............................",
            "............................",
        ],
        // Expanse-style Missile Frigate (28x16): wide winged twin-boom delta silhouette with dual engines
        SpriteKind::SpaceFrigate => &[
            "............................",
            ".......KKKKKKKKK............",
            "..CC..KSSMMMMMMMK...........",
            ".CLCCKSSMMMMMMMMMK..........",
            "..CC..KKKKMMMMMMMK..........",
            "..........KMMMMMMKKKK.......",
            ".........KSSMMMMMMMMMKKKK...",
            "........KSSMMGGGGMMMMMMMMLK.",
            "........KSSMMGGGGMMMMMMMMLK.",
            ".........KSSMMMMMMMMMKKKK...",
            "..........KMMMMMMKKKK.......",
            "..CC..KKKKMMMMMMMK..........",
            ".CLCCKSSMMMMMMMMMK..........",
            "..CC..KSSMMMMMMMK...........",
            ".......KKKKKKKKK............",
            "............................",
        ],
        // Expanse-style Line Destroyer (28x16): aggressive twin-prong hammerhead bow + long central golden railgun barrel
        SpriteKind::SpaceDestroyer => &[
            "............................",
            "................KKKKKKK.....",
            "...............KMMMMMMMK....",
            "..CC...KKKKKKKKMMMMMMMMK....",
            ".CLCC.KSSMMMMMMMMMMMMMMK....",
            "..CC..KSSMMSSSSSSKKKKKK.....",
            "......KSSMMSSCCCCKKKKKKKKKK.",
            "......KSSMMSSCCCCGGGGGGGGLLK",
            "......KSSMMSSCCCCGGGGGGGGLLK",
            "......KSSMMSSCCCCKKKKKKKKKK.",
            "..CC..KSSMMSSSSSSKKKKKK.....",
            ".CLCC.KSSMMMMMMMMMMMMMMK....",
            "..CC...KKKKKKKKMMMMMMMMK....",
            "...............KMMMMMMMK....",
            "................KKKKKKK.....",
            "............................",
        ],
        // Expanse-style Missile Cruiser (28x16): extra-long slim full-width hull with dorsal fin & bright gold-white trim
        SpriteKind::SpaceCruiser => &[
            "............................",
            "............................",
            "..........KKKKKK............",
            ".........KMMMMMMKK..........",
            "...KKKKKKSMMMMMMMKKKKKKKK...",
            ".CKSSMMMMGGGGGGGGMMMMMMMMLK.",
            "CLKSSMMMMMMMMMMMMMMMMMMMMLLK",
            "CLKSSMMLLLLLLLLLLLLMMMMMMLLK",
            "CLKSSMMLLLLLLLLLLLLMMMMMMLLK",
            "CLKSSMMMMMMMMMMMMMMMMMMMMLLK",
            ".CKSSMMMMGGGGGGGGMMMMMMMMLK.",
            "...KKKKKKSMMMMMMMKKKKKKKK...",
            ".........KMMMMMMKK..........",
            "..........KKKKKK............",
            "............................",
            "............................",
        ],
        // Expanse-style Heavy Dreadnought (28x16): massive tall rectangular cathedral battleship filling vertical height + quad drives
        SpriteKind::SpaceDreadnought => &[
            "....KKKKKKKKKKKKKKKKKKK.....",
            "...KLLLLMMMMMMMMMMMMMLLK....",
            ".CKSSMMMMGGGGGGGGGGMMMMMK...",
            "CLKSSMMMMMMMMMMMMMMMMMMMLK..",
            ".CKSSMMSSSSSSSSSSSSMMMMMLK..",
            "CLKSSMMSSCCCCCCCCSSMMMMMLLK.",
            "CLKSSMMSSCCLLLLCCSSMMMMMLLK.",
            "CLKSSMMSSCCLLLLCCSSMMMMMLLK.",
            "CLKSSMMSSCCLLLLCCSSMMMMMLLK.",
            "CLKSSMMSSCCCCCCCCSSMMMMMLLK.",
            ".CKSSMMSSSSSSSSSSSSMMMMMLK..",
            "CLKSSMMMMMMMMMMMMMMMMMMMLK..",
            ".CKSSMMMMGGGGGGGGGGMMMMMK...",
            "...KLLLLMMMMMMMMMMMMMLLK....",
            "....KKKKKKKKKKKKKKKKKKK.....",
            "............................",
        ],
        // Expanse-style Stealth Frigate (28x16): faceted dark stealth dagger with crisp silver bevels & hot gold-white core
        SpriteKind::SpaceStealth => &[
            "............................",
            "............................",
            ".............KKKK...........",
            "..........KKKLLLLK..........",
            ".......KKKLLMMSSSSKK........",
            "....KKKLLMMSSKKKSSSSKK......",
            "..KKLLMMSSKKRRRRKKSSSSKK....",
            ".KLLMMSSKKRRGGLLRRKKSSSSK...",
            ".KLLMMSSKKRRGGLLRRKKSSSSK...",
            "..KKSSSSSSKKRRRRKKSSSSKK....",
            "....KKKSSSSSSKKKSSSSKK......",
            ".......KKKSSSSSSSSKK........",
            "..........KKKSSSSK..........",
            ".............KKKK...........",
            "............................",
            "............................",
        ],
        // Expanse-style Orbital Defense Station / Railgun Platform (28x16): rotating hub + solar wings + cyan core
        SpriteKind::SpaceStation => &[
            "...........KKKKKK...........",
            "..........KCCCCCCK..........",
            "..........KCSSSSCK..........",
            "..........KCCCCCCK..........",
            ".......KKKKSSSSSSKKKK.......",
            ".....KKSSMMMMMMMMMMSSKK.....",
            ".KKKKSMMMMSSCCCCSSMMMMSKKKK.",
            "KCCCCSMMMMSCCLLCCSMMMMSCCCCK",
            "KCCCCSMMMMSCCLLCCSMMMMSCCCCK",
            ".KKKKSMMMMSSCCCCSSMMMMSKKKK.",
            ".....KKSSMMMMMMMMMMSSKK.....",
            ".......KKKKSSSSSSKKKK.......",
            "..........KCCCCCCK..........",
            "..........KCSSSSCK..........",
            "..........KCCCCCCK..........",
            "...........KKKKKK...........",
        ],
        // Air Fighter (28x16): sleek swept-wing interceptor / prop fighter with cockpit & tailfin
        SpriteKind::FighterPlane => &[
            ".............KK.............",
            "............KLLK............",
            "...........KMMMMK...........",
            "...........KMMCCK...........",
            "..........KMMMMMMK..........",
            "......KKKKMMRRRRMMKKKK......",
            "...KKKMMMMMMMMMMMMMMMMKKK...",
            ".KKLLMMMMMMMMMMMMMMMMMMLLKK.",
            ".KKKKKKKKKKMMMMMMKKKKKKKKKK.",
            "..........KMMMMMMK..........",
            "..........KMMSSMMK..........",
            "...........KMMMMK...........",
            "........KKKKMMMMKKKK........",
            ".......KMMMMMMMMMMMMK.......",
            "........KKKKKMMKKKKK........",
            ".............KK.............",
        ],
        // Air Bomber (28x16): wide 4-engine heavy bomber with broad straight wings & distinct engine pods
        SpriteKind::BomberPlane => &[
            "............KKKK............",
            "...........KLLLLK...........",
            "...........KMCCMK...........",
            "....KK..KK.KMMMMK.KK..KK....",
            ".KKKKGKKGGKKMMMMKKGGKKGKKKK.",
            "KMMMMMMMMMMMMMMMMMMMMMMMMMMK",
            "KMMMRRMMGGMMMMMMMMGGMMRRMMMK",
            "KMMMMMMMMMMMMMMMMMMMMMMMMMMK",
            ".KKKKKSSKKSSMMMMSSKKSSKKKKK.",
            "....KK..KK.KMMMMK.KK..KK....",
            "...........KMMMMK...........",
            "...........KMMMMK...........",
            "......KKKKKKMMMMKKKKKK......",
            ".....KMMMMMMMMMMMMMMMMK.....",
            "......KKKKKKKKKKKKKKKK......",
            "............................",
        ],
        // Anti-Air Gun / Flak (28x16): twin parallel elevated Flak barrels + angular armored gun shield on cruciform base
        SpriteKind::AntiAirGun => &[
            "..................KK..KK....",
            ".................KLLKKLLK...",
            "................KMMKKMMK....",
            "...............KMMKKMMK.....",
            "..............KMMKKMMK......",
            "..........KKKKMMKKMMK.......",
            ".........KLLLMMMKKMK........",
            ".........KLLMMMMMMK.........",
            "........KLLMMMMGGMK.........",
            "........KLLMMMMMMMK.........",
            "........KSSMMMMMMSSK........",
            ".....KKKKSSSSSSSSSSKKKK.....",
            "....KGGGGSSSSSSSSSSGGGGK....",
            ".....KKKKKKKKKKKKKKKKKK.....",
            "............................",
            "............................",
        ],
        // Aircraft Carrier (28x16): crisp squared-off flat-top flight deck with dark tarmac, white dashed runway & tall offset island
        SpriteKind::AircraftCarrier => &[
            "................KKKKK.......",
            "...............KLLLLMK......",
            "...............KMGGMMK......",
            "..KKKKKKKKKKKKKKMMMMMKKKKK..",
            ".KSSSSSSSSSSSSSSMMMMMSSSSSK.",
            ".KSSSSSSSSSSSSSSSSSSSSSSSSK.",
            ".KSSLLLSSLLLSSLLLSSLLLSSSSK.",
            ".KSSSSSSSSSSSSSSSSSSSSSSSSK.",
            ".KSSMMSSSSSSSSSSSSSSSSMMSSK.",
            ".KSSSSSSSSSSSSSSSSSSSSSSSSK.",
            "..KKKKKKKKKKKKKKKKKKKKKKKK..",
            ".CCCC..CCCC..CCCC..CCCC..CC.",
            "............................",
            "............................",
            "............................",
            "............................",
        ],
        // Wheeled Military Truck Transport (28x16): sharp boxy rectangular cargo bed, vertical cab with tall windshield & large wheels
        SpriteKind::TruckTransport => &[
            "............................",
            "..KKKKKKKKKKKKKKKK..........",
            "..KWWWWWWWWWWWWWWK..KKKKK...",
            "..KWWLLWWLLWWLLWWK.KMMMMMK..",
            "..KWWWWWWWWWWWWWWK.KMMCCCK..",
            "..KWWDDWWDDWWDDWWK.KMMCCCKK.",
            "..KWWWWWWWWWWWWWWK.KMMMMMMMK",
            "..KWWDDWWDDWWDDWWKKKMMMMMMMK",
            "..KKKKKKKKKKKKKKKKKKMMMMMMMK",
            ".KSSSSSSSSSSSSSSSSSSSMMMMMMK",
            ".KKKKKSSKKKKKKKKKKKSSKKKKKK.",
            "....KSMMK.........KSMMK.....",
            "....KMLMK.........KMLMK.....",
            ".....KKK...........KKK......",
            "............................",
            "............................",
        ],
        // Armored Halftrack / APC (28x16): open-top armored troop bed, pintle MG, sloped engine hood, large front wheel & rear tracks
        SpriteKind::HalftrackTransport => &[
            "............................",
            "...............KKKKKKK......",
            "...............KMMK.........",
            "..............KKMMKK........",
            "..KKKKKKKKKKKKKMMCCKK.......",
            "..KLLLLLLLLLLLLMMMMMMKK.....",
            "..KMMMMMMMMMMMMMMMMMMMMKK...",
            "..KMMSSSSSSSSSSMMMMMMMMMMK..",
            "..KSSSSSSSSSSSSSSSSSSSSSSK..",
            "..KKKKKKKKKKKKKKKSSSSKKSSKK.",
            "..KSLLKLLKLLKLLKSK..KSLLMK..",
            "..KSMMKMMKMMKMMKSK..KMLMMK..",
            "...KKKKKKKKKKKKKK....KKKK...",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::SciFiTrooper => &[
            "..........KKKKKK............",
            ".........KLLLLLLK...........",
            "........KLLMMMMLLK..........",
            "........KMKWWWWKMK..........",
            ".........KKWWWWKK...........",
            "........KSSMMMMSSK..........",
            ".......KSMMSSSSMMSKKKKKK....",
            ".......KSMMSSSSMMKSSKKRRK...",
            ".......KSSSMMMMSSKKKKKKK....",
            "........KSSDDDDSSK..........",
            "........KMMK..KMMK..........",
            "........KMMK..KMMK..........",
            ".......KSSK....KSSK.........",
            ".......KDDK....KDDK.........",
            "......KKKK......KKKK........",
            "............................",
        ],
        SpriteKind::ArmoredTrooper => &[
            "..........KKKKKK............",
            ".........KLLLLLLK...........",
            "........KLLKKKKLLK..........",
            "........KLLKLLKLLK..........",
            ".........KLKKKKLK...........",
            "........KLLLLLLLLK..........",
            ".......KLLLKLLKLLLKKKKKK....",
            ".......KLLLLLLLLLLKSSSKKK...",
            ".......KLLKKKKKKLLKKKKKK....",
            "........KLKLLLLKLK..........",
            "........KLLK..KLLK..........",
            "........KLMK..KMLK..........",
            ".......KLLK....KLLK.........",
            ".......KLLK....KLLK.........",
            "......KKKK......KKKK........",
            "............................",
        ],
        SpriteKind::EnergyBlade => &[
            ".......KKKKK............KK..",
            "......KDDDDDK..........KCK..",
            ".....KDDWWWDDK........KCLK..",
            ".....KDKWWWKDK.......KCLK...",
            "......KKWWWKK.......KCLK....",
            ".....KDDWWWDDK.....KCLK.....",
            "....KDDWWWWWWDDK..KCLK......",
            "....KDDWWWWWDDDK.KCLK.......",
            ".....KDDWWWWDDKKKSSK........",
            ".....KDDWWWWDDK.KKK.........",
            "....KDDWWWWWWDDK............",
            "....KDDWWDDWWDDK............",
            "...KDDWWK..KWWDDK...........",
            "...KDDDK....KDDDK...........",
            "..KKKKK......KKKKK..........",
            "............................",
        ],
        SpriteKind::SpeederBike => &[
            ".............KKKK...........",
            "............KLLLLK..........",
            "............KWWWWK..........",
            "...........KDDDDDK..........",
            "..........KDDWWWDDK.........",
            "...KKKK..KDDWWWWKK..........",
            "..KCCKKK.KWWWWWWKKKKKKKKKK..",
            ".KCCCSSKKKKKKKKKWWWWWWWWWWK.",
            "..KCCSSWWWWWWWWWWSSSSSSSSSK.",
            "...KKKKKKWWWWWWWWWWKKKKKKK..",
            "........KSSKKKKKKSSK........",
            ".......KCCK......KCCK.......",
            "......CCCC........CCCC......",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::HoverTank => &[
            "............KKKKKK..........",
            "..........KKLLLLLLKK........",
            ".........KLLMMMMMMLLKKKKKKKK",
            "........KLLMCCCCMMLLKMMMMRRK",
            "....KKKKKKKKMMMMMMMMKKKKKKKK",
            "..KKLLLLLLLLLLLLLLLLLLLLKK..",
            ".KLLMMMMMMMMMMMMMMMMMMMMLLK.",
            "KLMSSSSSSSSSSSSSSSSSSSSSSMLK",
            "KSSSSSSSSSSSSSSSSSSSSSSSSSSK",
            ".KKKKKKKKKKKKKKKKKKKKKKKKKK.",
            "..KCCCCCCCCCCCCCCCCCCCCCCK..",
            "...CCCCCCCCCCCCCCCCCCCCCC...",
            "............................",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::LightWalker => &[
            ".........KKKKKKKKK..........",
            "........KLLLLLLLLLK.........",
            ".......KLLMMKKMMKKLK........",
            ".......KLLMMMMMMMMLLKKK.....",
            ".......KMMSSSSSSSSMMKRRK....",
            "........KKKKKKKKKKKKKKK.....",
            "..........KSSMMSSK..........",
            ".........KSSK..KSSK.........",
            "........KMMK....KMMK........",
            ".........KSSK....KSSK.......",
            "..........KMMK....KMMK......",
            ".........KMMK....KMMK.......",
            "........KSSK....KSSK........",
            "......KKMMKK..KKMMKK........",
            "......KKKKKK..KKKKKK........",
            "............................",
        ],
        SpriteKind::HeavyWalker => &[
            ".....KKKKKKKKKKKKKK.........",
            "....KLLLLLLLLLLLLLLK..KKKK..",
            "...KLLMMLLLLLLLLMMLLKKLLLLK.",
            "...KLMSSMMMMMMMMSSMLKLLRRLK.",
            "...KLLMMSSSSSSSSMMLLKMMKKMK.",
            "....KKKKKKKKKKKKKKKK.KK..RR.",
            ".....KMMK..KMMK..KMMK.......",
            ".....KMMK..KMMK..KMMK.......",
            "....KSSK....KSSK..KSSK......",
            "....KMMK....KMMK..KMMK......",
            "....KMMK....KMMK...KMMK.....",
            "...KSSK....KSSK.....KSSK....",
            "...KMMK....KMMK.....KMMK....",
            "..KKMMKK..KKMMKK...KKMMKK...",
            "..KKKKKK..KKKKKK...KKKKKK...",
            "............................",
        ],
        SpriteKind::IonCannon => &[
            "......................KKK...",
            ".....................KCCCK..",
            "...................KKLLCK...",
            "..................KLLMMK....",
            "........KKKKKK...KLLMMK.....",
            "......KKLLLLLLKKKLLMMK......",
            ".....KLLLLLLLLLLLLMMK.......",
            "....KLLMMMMMMMMMMLLK........",
            "....KLLMMSSSSSSMMLLK........",
            "....KMMSSSSSSSSSSMMK........",
            ".....KMMMMMMMMMMMMK.........",
            "...KKKKKKKKKKKKKKKKKK.......",
            "..KSSMMMMMMMMMMMMMMSSK......",
            ".KSSSSSSSSSSSSSSSSSSSSK.....",
            ".KKKKKKKKKKKKKKKKKKKKKK.....",
            "............................",
        ],
        SpriteKind::HoverTransport => &[
            "............................",
            "............................",
            "......KKKKKKKKKKKKKKKK......",
            "....KKLLLLLLLLLLLLLLLLKK....",
            "...KLLMMMMMMMMMMMMMMCCLLK...",
            "..KLLMSSMMSSMMSSMMMMCCMLK...",
            ".KLLMMMMMMMMMMMMMMMMMMMMLLK.",
            ".KMMSSSSSSSSSSSSSSSSSSSSMMK.",
            ".KKKKKKKKKKKKKKKKKKKKKKKKKK.",
            "..KCCCCCCCCCCCCCCCCCCCCCCK..",
            "...CCCCCCCCCCCCCCCCCCCCCC...",
            "............................",
            "............................",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::StarFighterX => &[
            "....KKK.....................",
            "...KLLRKKKKKKKK.............",
            "....KKLLMMLLKK..............",
            "......KKLLMMLLKK............",
            "........KKLLMMLLKK..........",
            "..KKKK....KLLMMLLKKKKKKKK...",
            ".KCCSSKKKKKLLCCLLLLLLLLLLKK.",
            ".KCCSSLLLLLMMMMMMMMMMMMRRLLK",
            ".KCCSSKKKKKLLCCLLLLLLLLLLKK.",
            "..KKKK....KLLMMLLKKKKKKKK...",
            "........KKLLMMLLKK..........",
            "......KKLLMMLLKK............",
            "....KKLLMMLLKK..............",
            "...KLLRKKKKKKKK.............",
            "....KKK.....................",
            "............................",
        ],
        SpriteKind::StarBomber => &[
            "............................",
            "..KKKKKKKKKKKKKKK...........",
            ".KCCSSLLLLLLLLLLGKK.........",
            "..KKKKKKKKKKKKKKKGLK........",
            "............KKLLMMLLKKKK....",
            "...........KLLGGLLLLLLLLKK..",
            "..........KLLGGGLLCCLLLLLLK.",
            "..........KLLGGGLLCCLLLLLLK.",
            "...........KLLGGLLLLLLLLKK..",
            "............KKLLMMLLKKKK....",
            "..KKKKKKKKKKKKKKKGLK........",
            ".KCCSSLLLLLLLLLLGKK.........",
            "..KKKKKKKKKKKKKKK...........",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::TwinPodFighter => &[
            "....KKKK............KKKK....",
            "...KSSSSK..........KSSSSK...",
            "..KSSKKSSK........KSSKKSSK..",
            "..KSKSSKSK..KKKK..KSKSSKSK..",
            "..KSKSSKSK.KLLLLK.KSKSSKSK..",
            "..KSKSSKSKKLLKKLLKKSKSSKSK..",
            "..KSKSSKSKKLKCCKLKKSKSSKSK..",
            "..KSKSSKSSSLKKKKLSSSKSSKSK..",
            "..KSKSSKSKKLKCCKLKKSKSSKSK..",
            "..KSKSSKSKKLLKKLLKKSKSSKSK..",
            "..KSKSSKSK.KMMMMK.KSKSSKSK..",
            "..KSKSSKSK..KKKK..KSKSSKSK..",
            "..KSSKKSSK........KSSKKSSK..",
            "...KSSSSK..........KSSSSK...",
            "....KKKK............KKKK....",
            "............................",
        ],
        SpriteKind::AssaultShuttle => &[
            ".............KK.............",
            "............KLLK............",
            "............KLMK............",
            "...........KLLMK............",
            "...........KLLMK............",
            "..........KLLMMK............",
            ".........KLLMMLLK...........",
            "........KLLCCCCLLK..........",
            ".......KLLMMMMMMLLK.........",
            "......KLLMKLLLLKMLLK........",
            ".....KLLMK.KMMK.KMLLK.......",
            "....KLLMK..KSSK..KMLLK......",
            "...KLLMK....KK....KMLLK.....",
            "..KLLMK............KMLLK....",
            "..KKKK..............KKKK....",
            "............................",
        ],
        SpriteKind::BlockadeRunner => &[
            "............................",
            "............................",
            "..KKKK................KKKK..",
            ".KCCSK...............KLLLLK.",
            ".KCCSSKKKK.........KKLLLLLLK",
            ".KCCSSLLLLKKKKKKKKKLLRRRRLLK",
            ".KCCSSLLLLLLLLLLLLLLLLLLLLLK",
            ".KCCSSMMMMMMRRRRMMMMMMCCMMMK",
            ".KCCSSLLLLLLLLLLLLLLLLLLLLLK",
            ".KCCSSLLLLKKKKKKKKKLLRRRRLLK",
            ".KCCSSKKKK.........KKLLLLLLK",
            ".KCCSK...............KLLLLK.",
            "..KKKK................KKKK..",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::OrganicCruiser => &[
            "............................",
            "............................",
            "........KKKKKKKKKKKK........",
            "....KKKKLLLLLLLLLLLLKKKK....",
            "..KKLLLLMMMMLLLLMMMMLLLLKK..",
            ".KCCSSLLLLLLLLLLLLLLLLLLLLK.",
            "KCCCSSMMLLCCMMLLCCMMLLCCMMMK",
            "KCCCSSLLLLLLLLLLLLLLLLLLLLLK",
            "KCCCSSMMMMMMMMMMMMMMMMMMMMMK",
            ".KCCSSMMSSSSMMMMSSSSMMMMSSK.",
            "..KKSSSSSSSSSSSSSSSSSSSSKK..",
            "....KKKKKKKKKKKKKKKKKKKK....",
            "............................",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::WedgeDestroyer => &[
            ".....KKK....................",
            "....KLLLK...................",
            "....KLMKK...................",
            ".....KMK....................",
            "...KKLLLK...................",
            "..KLLLLLLKKK................",
            ".KCCSSLLLLLLKKKKK...........",
            ".KCCSSLLLLLLLLLLLKKKKKK.....",
            ".KCCSSLLLLLLLLLLLLLLLLLKKKK.",
            ".KCCSSMMMMMMMMMMMMMMMMMMMMMK",
            ".KCCSSMMMMMMMMMMMSSSSSSKKKK.",
            "..KSSSSSSSSSSSSSSKKKKKK.....",
            "...KKKKKKKKKKKKKK...........",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::BattleStation => &[
            ".........KKKKKKKKKK.........",
            ".......KKLLLLLLLLLLKK.......",
            "......KLLLLLLLLMMKKKKK......",
            ".....KLLLLLLLLKSSSEKKLK.....",
            "....KLLLLLLLLKSSSEEEKKLK....",
            "....KLLMMMMLLKSSSSSSKMLK....",
            "...KLLMMMMMMLLKKSSKKMMLMK...",
            "...KKKKKKKKKKKKKKKKKKKKKK...",
            "...KSSSSSSSSSSSSSSSSSSSSK...",
            "....KMMSSSSSSSSSSSSSSMMK....",
            "....KMMSSSSSSSSSSSSSSMMK....",
            ".....KMMSSSSSSSSSSSSMMK.....",
            "......KSSSSSSSSSSSSSSK......",
            ".......KKSSSSSSSSSSKK.......",
            ".........KKKKKKKKKK.........",
            "............................",
        ],
        SpriteKind::BattleDroid => &[
            "..........KKKKKK............",
            ".........KWWWWWWKK..........",
            "........KWWGGGGWWWK.........",
            ".........KKKKWWWWWK.........",
            "..........KWWK.KKK..........",
            "........KKWGGWK.............",
            ".......KDDWGGWWKKKKKKK......",
            ".......KDDKWWWKSSSSSSKK.....",
            "........KK.KWWK.KKKKKK......",
            "...........KDDK.............",
            "..........KWKKWK............",
            "..........KWKKWK............",
            ".........KWDKKDWK...........",
            ".........KDK..KDK...........",
            "........KKK....KKK..........",
            "............................",
        ],
        SpriteKind::HeavyDroid => &[
            ".........KKKKKKKK...........",
            ".......KKMMMMMMMMKK.........",
            "......KMMLLLLLLLLMMK........",
            ".....KMMLLMRRMLLLLMMK.......",
            ".....KMSSSSSSSSSSSSMK.......",
            "....KMMSSMMMMMMMMSSMMKKKK...",
            "....KMMSSMMMMMMMMSSMMKSSSK..",
            "....KSSKKMMMMMMMMKKSSKKKK...",
            ".....KK..KMMMMMMK..KK.......",
            ".........KSSMMSSK...........",
            "........KMMK..KMMK..........",
            "........KMMK..KMMK..........",
            ".......KSSK....KSSK.........",
            ".......KMMK....KMMK.........",
            "......KKKK......KKKK........",
            "............................",
        ],
        SpriteKind::DroidTankAAT => &[
            "..........KKKKKK............",
            ".........KWWWWWWKKKKKKKKK...",
            "........KWWGGGGWKSSMMMMRRK..",
            "........KWWGGGGWKKKKKKKKK...",
            ".........KDDDDDK............",
            ".....KKKKKKKKKKKKKK.........",
            "...KKWWWWWWWWWWWWWWKK.......",
            "..KWWGGGGGGGGGGGGGGWWKKK....",
            ".KWWGGGGGGGGGGGGGGGGGGWWKK..",
            ".KDDDDDDDDDDDDDDDDDDDDDDWWK.",
            "..KKKKKKKKKKKKKKKKKKKKKKKK..",
            "...KCCCCCCCCCCCCCCCCCCCCK...",
            "....CCCCCCCCCCCCCCCCCCCC....",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::DroidFighter => &[
            ".....KKKK..........KKKK.....",
            "....KSSSSK........KSSSSK....",
            "...KSSMMSSK......KSSMMSSK...",
            "..KSSMKKMSSK....KSSMKKMSSK..",
            "..KSKSSSKSSKKKKKKSSKSSSKSSK.",
            "..KSKSSSKSSKMMMMKSSKSSSKSSK.",
            "..KSKSSSKSSKMRRMKSSKSSSKSSK.",
            "..KSKSSSKSSKMMMMKSSKSSSKSSK.",
            "..KSKSSSKSSKCCCCKSSKSSSKSSK.",
            "..KSSMKKMSSKKKKKKSSMKKMSSK..",
            "...KSSMMSSK......KSSMMSSK...",
            "....KSSSSK........KSSSSK....",
            ".....KKKK..........KKKK.....",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::RingBattleship => &[
            "........KKKKKKKKKKKK........",
            ".....KKKMMMMMMMMMMMMKKK.....",
            "...KKMMLLLLLLLLLLLLLLMMKK...",
            "..KMMLLMMMMMMMMMMMMMMLLMMK..",
            ".KCCSSMMKKKK....KKKKMMSSMMK.",
            ".KCCSSMK..KKKKKKKK..KMMKKKK.",
            ".KCCSSMK.KMMLLLLMMK..KK.....",
            ".KCCSSMK.KMMLCCLMKK.........",
            ".KCCSSMK.KMMMMMMMMK..KK.....",
            ".KCCSSMK..KKKKKKKK..KMMKKKK.",
            ".KCCSSMMKKKK....KKKKMMSSMMK.",
            "..KMMLLMMMMMMMMMMMMMMLLMMK..",
            "...KKMMSSSSSSSSSSSSSSMMKK...",
            ".....KKKSSSSSSSSSSSSKKK.....",
            "........KKKKKKKKKKKK........",
            "............................",
        ],
        SpriteKind::SixLegWalker => &[
            ".............KKKKKKKKKKKK...",
            "............KLLLLLLLLLLRRK..",
            "......KKKKKKKSSSSSSSSKKKK...",
            "....KKLLLLLLLLLLLLLLKK......",
            "...KLLMMRRRRRRRRRRMMLLKK....",
            "..KLLMMMMMMMMMMMMMMMMMMLLK..",
            "..KMMSSSSSSSSSSSSSSSSCCMMK..",
            "...KKKKKKKKKKKKKKKKKKKKKK...",
            "....KMMK..KMMK..KMMK..KMMK..",
            "...KSSK...KSSK..KSSK...KSSK.",
            "...KMMK...KMMK..KMMK...KMMK.",
            "..KSSK....KSSK..KSSK....KSSK",
            "..KKMMK..KKMMK..KKMMK..KKMMK",
            "..KKKKK..KKKKK..KKKKK..KKKKK",
            "............................",
            "............................",
        ],
        SpriteKind::GunshipLAAT => &[
            "............KKKKKK..........",
            "..........KKLLLLLLKK........",
            "........KKLLRRLLRRLLKK......",
            "......KKLLLLLLLLCCLLLLKK....",
            "..KKKKKLLMMRRRRRCCMMLLLLKK..",
            ".KCCSSLLLLLMMMMMCCMMLLCCLLK.",
            ".KCCSSLLLLLMMMMMMMMMLLLLLLK.",
            "..KKKKKLLSSSSSSSSSSSSSSLLK..",
            "......KKLLSSKKLLLLKKSSLLKK..",
            "....KKLLMMKK..KKKK..KKMMLLKK",
            "...KLLRRKK............KKRRLL",
            "..KCCKK..................KKC",
            "...KK......................K",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::DeltaFighter => &[
            "............................",
            "............................",
            "..KKKK......................",
            ".KCCSSKKKKK.................",
            ".KCCSSLLLLLKKKKKK...........",
            ".KCCSSLLRRRRLLLLLKKKKKK.....",
            ".KCCSSLLLLLLCCLLLLLLLLLKKKK.",
            ".KCCSSLLRRRRCCRRRRRRRRRRLLLK",
            ".KCCSSLLLLLLCCLLLLLLLLLKKKK.",
            ".KCCSSLLRRRRLLLLLKKKKKK.....",
            ".KCCSSLLLLLKKKKKK...........",
            ".KCCSSKKKKK.................",
            "..KKKK......................",
            "............................",
            "............................",
            "............................",
        ],
        SpriteKind::TwinBridgeCruiser => &[
            "....KKK..KKK................",
            "...KLLK..KLLK...............",
            "....KMK..KMK................",
            "...KKLLLLLLKK...............",
            "..KLLLLLLLLLLKKKK...........",
            ".KCCSSLLLLLLLLLLLKKKKKK.....",
            ".KCCSSLLRRRRRRRRRLLLLLLKKKK.",
            ".KCCSSLLRRRRRRRRRRRRRRRRLLLK",
            ".KCCSSLLRRRRRRRRRLLLLLLKKKK.",
            ".KCCSSMMMMMMMMMMMKKKKKK.....",
            "..KSSSSSSSSSSKKKK...........",
            "...KKKKKKKKKK...............",
            "............................",
            "............................",
            "............................",
            "............................",
        ],
    };

    let src_h = sprite.len() as i32;
    let src_w = sprite[0].len() as i32;
    let scale_x = max_w as f32 / src_w as f32;
    let scale_y = max_h as f32 / src_h as f32;
    let scale = scale_x.min(scale_y).max(0.5);
    let dst_w = ((src_w as f32) * scale).round() as i32;
    let dst_h = ((src_h as f32) * scale).round() as i32;
    let x0 = cx - dst_w / 2;
    let y0 = cy - dst_h / 2;

    for dy in 0..dst_h {
        let sy = ((dy * src_h) / dst_h).clamp(0, src_h - 1) as usize;
        let row_bytes = sprite[sy].as_bytes();
        for dx in 0..dst_w {
            let sx = ((dx * src_w) / dst_w).clamp(0, src_w - 1) as usize;
            let col = match row_bytes[sx] {
                b'K' => [14, 16, 24, 255],
                b'L' => [252, 252, 255, 255],
                b'M' => [198, 210, 226, 255],
                b'S' => [92, 104, 122, 255],
                b'G' => [252, 206, 62, 255],
                b'W' => [186, 120, 58, 255],
                b'D' => [124, 76, 36, 255],
                b'R' => [238, 62, 68, 255],
                b'C' => [95, 215, 245, 255],
                b'E' => [116, 162, 74, 255],
                _ => continue,
            };
            blend_px(img, x0 + dx, y0 + dy, col);
        }
    }
}

fn draw_digit_3x5(img: &mut RgbaImage, x: i32, y: i32, d: u8, scale: i32, col: [u8; 4]) {
    let glyph: [u8; 5] = match d {
        0 => [0b111, 0b101, 0b101, 0b101, 0b111],
        1 => [0b010, 0b110, 0b010, 0b010, 0b111],
        2 => [0b111, 0b001, 0b111, 0b100, 0b111],
        3 => [0b111, 0b001, 0b111, 0b001, 0b111],
        4 => [0b101, 0b101, 0b111, 0b001, 0b001],
        5 => [0b111, 0b100, 0b111, 0b001, 0b111],
        6 => [0b111, 0b100, 0b111, 0b101, 0b111],
        7 => [0b111, 0b001, 0b001, 0b010, 0b010],
        8 => [0b111, 0b101, 0b111, 0b101, 0b111],
        _ => [0b111, 0b101, 0b111, 0b001, 0b111],
    };
    for (row, bits) in glyph.iter().enumerate() {
        for col_i in 0..3 {
            if (bits >> (2 - col_i)) & 1 == 1 {
                fill_rect(img, x + col_i * scale, y + row as i32 * scale, scale, scale, col);
            }
        }
    }
}

fn draw_number_3x5(img: &mut RgbaImage, x: i32, y: i32, val: i32, scale: i32, col: [u8; 4]) {
    let v = val.clamp(0, 99) as u8;
    if v >= 10 {
        draw_digit_3x5(img, x, y, v / 10, scale, col);
        draw_digit_3x5(img, x + 4 * scale, y, v % 10, scale, col);
    } else {
        draw_digit_3x5(img, x + 2 * scale, y, v, scale, col);
    }
}

/// Crisp 5x7 uppercase bitmap font for pixel-art title banner.
pub(super) fn draw_text_5x7(img: &mut RgbaImage, x: i32, y: i32, text: &str, scale: i32, col: [u8; 4]) {
    let mut cx = x;
    for ch in text.chars() {
        let rows: [u8; 7] = match ch {
            'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
            'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
            'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
            'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
            'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
            'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
            'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
            'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
            _ => [0; 7],
        };
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    fill_rect(img, cx + rx * scale, y + ry as i32 * scale, scale, scale, col);
                }
            }
        }
        cx += 6 * scale;
    }
}

