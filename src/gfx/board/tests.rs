use super::*;
use crate::data::UnitType;
use crate::app::App;
use crate::data::load_all_campaigns;
use crate::gfx::{BASE_HEX_DX, BASE_HEX_DY, BASE_HEX_R};
use std::path::Path;

fn battle_app(campaign_id: &str) -> App {
    let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
    let idx = campaigns.iter().position(|c| c.meta.id == campaign_id).unwrap();
    let mut app = App::new(campaigns, false, true, (8, 16), "Sixel");
    app.start_new_campaign(idx);
    app.launch_current_battle();
    if let Some(g) = app.game.as_mut() {
        g.deployment_phase = false;
    }
    app
}

fn render(app: &App, w: u32, h: u32) -> RgbaImage {
    let g = app.game.as_ref().unwrap();
    let z = app.gfx_zoom();
    let mut cache = TileCache::default();
    render_board(w, h, app, g, BASE_HEX_R * z, (BASE_HEX_DX * z).round() as i32, (BASE_HEX_DY * z).round() as i32, app.tileset, &mut cache)
}

/// `cargo test --release board_timing -- --ignored --nocapture`
#[test]
#[ignore]
fn board_timing() {
    for set in TileSet::ALL {
        let mut app = battle_app("ww1_west");
        app.tileset = set;
        let g = app.game.as_ref().unwrap();
        let z = app.gfx_zoom();
        let mut cache = TileCache::default();
        let mut frame = || render_board(1600, 900, &app, g, BASE_HEX_R * z, (BASE_HEX_DX * z).round() as i32, (BASE_HEX_DY * z).round() as i32, set, &mut cache);
        let t = std::time::Instant::now();
        let _ = frame();
        let cold = t.elapsed();
        let t = std::time::Instant::now();
        for _ in 0..5 {
            let _ = frame();
        }
        eprintln!("{}: first frame {:?}, cached {:?} / frame", set.id(), cold, t.elapsed() / 5);
    }
}

#[test]
fn board_renders_every_campaign() {
    let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
    for c in &campaigns {
        for set in TileSet::ALL {
            let mut app = battle_app(&c.meta.id);
            app.tileset = set;
            assert_eq!(render(&app, 400, 300).dimensions(), (400, 300));
        }
    }
}

/// Every unit type of a campaign as a counter on plain ground, to judge legibility side by side:
/// `BLITZ_PREVIEW_DIR=/tmp/x cargo test counter_gallery -- --ignored`
#[test]
#[ignore]
fn counter_gallery() {
    let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
    for (set, id) in TileSet::ALL.iter().flat_map(|&t| ["middle_earth", "clone_wars", "galactic_civil_war"].map(|i| (t, i))) {
        let mut app = battle_app(id);
        app.tileset = set;
        let g = app.game.as_ref().unwrap();
        let types: Vec<&UnitType> = g.campaign.unit_list.iter().filter(|t| !t.is_transport()).collect();
        let r = 48.0f32;
        let cols = 10;
        let rows = types.len().div_ceil(cols) as u32;
        let mut img = RgbaImage::from_pixel(cols as u32 * 90 + 20, rows * 80 + 20, Rgba([0x5B, 0x6A, 0x48, 255]));
        for (i, ut) in types.iter().enumerate() {
            let side = if ut.faction == g.campaign.meta.player_faction.id { Side::Player } else { Side::Enemy };
            let mut u = g.units[0].clone();
            u.type_id = ut.id.clone();
            u.side = side;
            u.experience = (i as i32 % 4) * 110;
            u.strength = 10 - (i as i32 % 3) * 3;
            u.pos = Hex::new(-50, -50);
            let cx = 55 + (i % cols) as i32 * 90;
            let cy = 40 + (i / cols) as i32 * 80;
            app.tileset.style().draw_counter(&mut img, cx, cy, r, &u, g, false);
        }
        img.save(format!("{}/gallery_{}_{}.png", dir, app.tileset.id(), id)).unwrap();
    }
}

/// `BLITZ_PREVIEW_DIR=/tmp/x cargo test board_preview -- --ignored`
#[test]
#[ignore]
fn board_preview() {
    let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
    for (set, id) in TileSet::ALL.iter().flat_map(|&t| ["napoleonic", "ww1_desert", "solar_expanse", "punic_wars"].map(|i| (t, i))) {
        let mut app = battle_app(id);
        app.tileset = set;
        let g = app.game.as_ref().unwrap();
        if let Some(u) = g.units.iter().find(|u| u.side == Side::Player) {
            let (uid, pos) = (u.id, u.pos);
            app.selected_unit_id = Some(uid);
            app.cursor = pos;
            app.gfx_cursor = Some(pos);
            let g = app.game.as_ref().unwrap();
            let (reach, tr) = g.reachable_split_for_unit(uid);
            app.reachable = reach;
            app.transport_reachable = tr;
            app.attackable_hexes = g.attackable_targets(uid).iter().filter_map(|&t| g.unit_by_id(t)).map(|t| t.pos).collect();
            app.camera_col = (pos.col - 5).max(0);
            app.camera_row = (pos.row - 3).max(0);
        }
        if let Some(g) = app.game.as_mut() {
            g.fow_enabled = false;
            g.recompute_visibility();
            if let Some(u) = g.units.iter_mut().find(|u| u.side == Side::Player) {
                u.experience = 240;
            }
        }
        render(&app, 1100, 640).save(format!("{}/board_{}_{}.png", dir, app.tileset.id(), id)).unwrap();
        app.gfx_zoom_idx = 1;
        render(&app, 1100, 640).save(format!("{}/board_{}_{}_far.png", dir, app.tileset.id(), id)).unwrap();
    }
}


/// Close-ups of iconic storybook figures: `BLITZ_PREVIEW_DIR=/tmp/x cargo test icon_closeups -- --ignored`
#[test]
#[ignore]
fn icon_closeups() {
    let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
    let picks = [
        ("middle_earth", vec!["fp_istari", "sh_nazgul", "fp_elven_archers", "sh_uruk_hai", "fp_citadel_guard", "sh_dark_tower"]),
        ("clone_wars", vec!["rep_clone", "rep_arc_trooper", "rep_jedi_general", "cis_b1_droid", "cis_b2_droid", "cis_sith_commander"]),
        ("galactic_civil_war", vec!["imp_stormtrooper", "imp_death_trooper", "imp_sith", "reb_jedi", "imp_atat", "imp_tie_fighter"]),
    ];
    for set in [TileSet::Storybook, TileSet::Realistic] {
    for (camp, ids) in picks.iter() {
        let mut app = battle_app(camp);
        app.tileset = set;
        let g = app.game.as_ref().unwrap();
        let bg = if set == TileSet::Realistic { Rgba([0x5E, 0x74, 0x3A, 255]) } else { Rgba([0x8D, 0xC2, 0x6F, 255]) };
        let mut img = RgbaImage::from_pixel(ids.len() as u32 * 190 + 20, 210, bg);
        for (i, id) in ids.iter().enumerate() {
            let ut = g.campaign.unit_types.get(*id).unwrap();
            let mut u = g.units[0].clone();
            u.type_id = id.to_string();
            u.side = if ut.faction == g.campaign.meta.player_faction.id { Side::Player } else { Side::Enemy };
            u.experience = 200;
            u.embarked = false;
            u.transport_id = None;
            app.tileset.style().draw_counter(&mut img, 105 + i as i32 * 190, 95, 110.0, &u, g, false);
        }
        img.save(format!("{}/closeup_{}_{}.png", dir, set.id(), camp)).unwrap();
    }
    }
}


#[test]
#[ignore]
fn realistic_sheet() {
    // Large renders of realistic miniatures for visual review.
    let dir = std::env::var("BLITZ_PREVIEW_DIR").unwrap_or_else(|_| ".".to_string());
    let r: f32 = std::env::var("BLITZ_SHEET_R").ok().and_then(|v| v.parse().ok()).unwrap_or(120.0);
    let only: Vec<String> = std::env::var("BLITZ_SHEET_ONLY").map(|v| v.split(',').map(str::to_string).collect()).unwrap_or_default();
    for camp in ["napoleonic", "ww1_west", "gallic_wars", "punic_wars", "civil_war", "ww1_desert", "crimean", "middle_earth"] {
        let mut app = battle_app(camp);
        app.tileset = TileSet::Realistic;
        let g = app.game.as_ref().unwrap();
        let mut ids: Vec<&String> = g.campaign.unit_types.keys().filter(|id| only.is_empty() || only.contains(id)).collect();
        ids.sort();
        if ids.is_empty() {
            continue;
        }
        let cols = 8.min(ids.len());
        let rows = ids.len().div_ceil(cols);
        let (cw, ch) = ((r * 1.92) as u32, (r * 2.1) as u32);
        let mut img = RgbaImage::from_pixel(cols as u32 * cw, rows as u32 * ch, Rgba([0x5E, 0x74, 0x3A, 255]));
        for (i, id) in ids.iter().enumerate() {
            let ut = g.campaign.unit_types.get(*id).unwrap();
            let mut u = g.units[0].clone();
            u.type_id = id.to_string();
            u.side = if ut.faction == g.campaign.meta.player_faction.id { Side::Player } else { Side::Enemy };
            u.experience = 0;
            u.embarked = false;
            u.transport_id = None;
            let (cx, cy) = ((i % cols) as i32 * cw as i32 + cw as i32 / 2, (i / cols) as i32 * ch as i32 + (r * 1.25) as i32);
            app.tileset.style().draw_counter(&mut img, cx, cy, r, &u, g, false);
        }
        img.save(format!("{}/sheet_{}.png", dir, camp)).unwrap();
    }
}
