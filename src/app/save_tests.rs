//! Save and load: a game saved and loaded again must continue exactly as if it had never left
//! memory (same units, objectives, weather, prestige, random numbers, log).

use super::*;
use crate::data::load_all_campaigns;
use std::path::Path;

fn temp_save(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("blitzterm-test-{}-{}", std::process::id(), tag)).join("save.toml")
}

fn app_with_save(tag: &str) -> App {
    let campaigns = load_all_campaigns(Path::new("campaigns")).expect("campaigns load");
    let mut app = App::new(campaigns, false, false, (8, 16), "Halfblocks");
    app.save_path = temp_save(tag);
    let _ = std::fs::remove_file(&app.save_path);
    app.save_summary = None; // never the player's real save
    app
}

fn key(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::from(code));
}

/// Ends the player's turn and plays the enemy's turn to the end at once.
fn end_turn(app: &mut App) {
    key(app, KeyCode::Char('t'));
    app.skip_ai_animation();
}

/// Lines that differ between two snapshots (readable failure messages).
fn diff(a: &str, b: &str) -> String {
    a.lines()
        .zip(b.lines())
        .enumerate()
        .filter(|(_, (x, y))| x != y)
        .take(12)
        .map(|(i, (x, y))| format!("{}: {}  |  {}", i, x, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn snapshot(app: &App) -> String {
    let g = app.game.as_ref().expect("battle running");
    toml::to_string(&g.to_saved_state()).expect("battle state serialises")
}

/// For every campaign: play a few turns, save, play on; load, play on the same way — both
/// continuations must be identical, and the loaded state equal to the saved one.
#[test]
fn battle_continues_identically_after_save_and_load() {
    let mut app = app_with_save("battle");
    let mut checked = 0;
    for ci in 0..app.campaigns.len() {
        let id = app.campaigns[ci].meta.id.clone();
        app.open_debug_window(crate::app::DebugWindow::Deployment, ci, Some(0)).unwrap();
        key(&mut app, KeyCode::Char('t')); // finish deployment
        for _ in 0..2 {
            if app.screen != Screen::Playing {
                break;
            }
            end_turn(&mut app);
        }
        if app.screen != Screen::Playing {
            continue; // the battle ended already; nothing to continue
        }
        key(&mut app, KeyCode::F(5));
        assert!(
            app.status_message.as_deref().unwrap_or("").starts_with("Zapisano"),
            "{}: {:?}",
            id,
            app.status_message
        );
        let saved = snapshot(&app);
        let saved_progress = toml::to_string(app.progress.as_ref().unwrap()).unwrap();

        end_turn(&mut app);
        let continued = snapshot(&app);

        key(&mut app, KeyCode::F(9));
        assert_eq!(app.confirm_dialog, Some(ConfirmAction::LoadGame), "{}: F9 in a battle asks first", id);
        key(&mut app, KeyCode::Enter);
        assert_eq!(app.screen, Screen::Playing, "{}: {:?}", id, app.status_message);
        let loaded = snapshot(&app);
        assert!(loaded == saved, "{}: loaded battle differs from the saved one:\n{}", id, diff(&saved, &loaded));
        assert_eq!(toml::to_string(app.progress.as_ref().unwrap()).unwrap(), saved_progress, "{}", id);

        end_turn(&mut app);
        let replayed = snapshot(&app);
        assert!(replayed == continued, "{}: the battle went differently after loading:\n{}", id, diff(&continued, &replayed));
        checked += 1;
    }
    assert!(checked >= app.campaigns.len() - 1, "only {} campaigns checked", checked);
    // The write goes through a temporary file that does not stay behind.
    assert!(!app.save_path.with_extension("toml.tmp").exists());
}

/// The HQ (core army, prestige, next battle) survives a save and load unchanged.
#[test]
fn hq_survives_save_and_load() {
    let mut app = app_with_save("hq");
    app.open_debug_window(crate::app::DebugWindow::Hq, 0, None).unwrap();
    key(&mut app, KeyCode::F(5));
    let saved = toml::to_string(app.progress.as_ref().unwrap()).unwrap();
    // Change the HQ, then load: the change must be gone.
    key(&mut app, KeyCode::Char('r'));
    app.progress.as_mut().unwrap().prestige += 999;
    key(&mut app, KeyCode::F(9));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.screen, Screen::CampaignHQ);
    assert_eq!(toml::to_string(app.progress.as_ref().unwrap()).unwrap(), saved);
    assert!(app.save_summary.as_deref().unwrap_or("").contains("Sztab"));
}

/// Any random-number state can be written: TOML integers are signed 64-bit.
#[test]
fn any_rng_state_serialises() {
    let mut app = app_with_save("rng");
    app.open_debug_window(crate::app::DebugWindow::Battle, 0, Some(0)).unwrap();
    let mut state = app.game.as_ref().unwrap().to_saved_state();
    for v in [0u64, 1, i64::MAX as u64, i64::MAX as u64 + 1, u64::MAX] {
        state.rng_state = v;
        let text = toml::to_string(&state).expect("serialises");
        let back: crate::game::SavedBattleState = toml::from_str(&text).expect("parses");
        assert_eq!(back.rng_state, v);
    }
}

/// The same battle played twice the same way goes exactly the same: the enemy's choices do not
/// depend on hash-map order (needed for saves to continue faithfully).
#[test]
fn enemy_turns_are_repeatable() {
    let mut a = app_with_save("repeat_a");
    let mut b = app_with_save("repeat_b");
    for ci in 0..a.campaigns.len() {
        for app in [&mut a, &mut b] {
            app.open_debug_window(crate::app::DebugWindow::Deployment, ci, Some(0)).unwrap();
            key(app, KeyCode::Char('t'));
            for _ in 0..3 {
                if app.screen == Screen::Playing {
                    end_turn(app);
                }
            }
        }
        if a.game.is_none() || b.game.is_none() {
            continue;
        }
        let (x, y) = (snapshot(&a), snapshot(&b));
        assert!(x == y, "{}:\n{}", a.campaigns[ci].meta.id, diff(&x, &y));
    }
}

/// Saving during deployment and loading brings the deployment phase back.
#[test]
fn deployment_phase_survives_save_and_load() {
    let mut app = app_with_save("deploy");
    app.open_debug_window(crate::app::DebugWindow::Deployment, 0, Some(0)).unwrap();
    key(&mut app, KeyCode::F(5));
    let saved = snapshot(&app);
    key(&mut app, KeyCode::Char('t'));
    key(&mut app, KeyCode::F(9));
    key(&mut app, KeyCode::Enter);
    assert!(app.game.as_ref().unwrap().deployment_phase);
    assert_eq!(snapshot(&app), saved);
}

/// Declining the load question keeps the game in progress untouched.
#[test]
fn declining_load_keeps_the_battle() {
    let mut app = app_with_save("decline");
    app.open_debug_window(crate::app::DebugWindow::Battle, 0, Some(0)).unwrap();
    key(&mut app, KeyCode::F(5));
    end_turn(&mut app);
    let current = snapshot(&app);
    key(&mut app, KeyCode::F(9));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.confirm_dialog, None);
    assert_eq!(snapshot(&app), current);
}

/// A damaged save file is reported with its cause and changes nothing.
#[test]
fn damaged_save_is_reported() {
    let mut app = app_with_save("damaged");
    std::fs::create_dir_all(app.save_path.parent().unwrap()).unwrap();
    std::fs::write(&app.save_path, "to nie jest zapis = [").unwrap();
    app.screen = Screen::MainMenu;
    key(&mut app, KeyCode::Char('w'));
    let msg = app.status_message.clone().unwrap_or_default();
    assert!(msg.starts_with("Nie można wczytać zapisu"), "{}", msg);
    assert!(msg.contains("Uszkodzony"), "{}", msg);
    assert_eq!(app.screen, Screen::MainMenu);
}

