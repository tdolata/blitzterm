//! Arena: two AIs play whole battles against each other, so a change to an AI can be measured
//! instead of guessed. `cargo test --release arena -- --ignored --nocapture`

use super::{run_side_turn, AiKind};
use crate::data::load_all_campaigns;
use crate::game::{GameState, ScenarioOutcome, Side};
use std::path::Path;

#[derive(Default, Debug, Clone, Copy)]
struct Tally {
    battles: u32,
    major: u32,
    minor: u32,
    defeat: u32,
    /// Strength left on each side at the end, summed over battles.
    player_strength: i64,
    enemy_strength: i64,
}

impl Tally {
    fn player_score(&self) -> f32 {
        (self.major * 2 + self.minor) as f32 / self.battles.max(1) as f32
    }
}

/// Plays one battle to its end: `player` commands the player's side, `enemy` the other.
fn play(camp: &crate::data::LoadedCampaign, sc: usize, player: AiKind, enemy: AiKind) -> (ScenarioOutcome, i64, i64) {
    let cfg = super::llm::LlmConfig::default();
    let mut g = GameState::new(camp.clone(), sc, None);
    g.enter_deployment_phase();
    g.finish_deployment();
    for _ in 0..(g.max_turns + 5) {
        if g.outcome != ScenarioOutcome::Ongoing {
            break;
        }
        run_side_turn(&mut g, Side::Player, player, &cfg);
        g.end_player_turn();
        if g.outcome != ScenarioOutcome::Ongoing {
            break;
        }
        run_side_turn(&mut g, Side::Enemy, enemy, &cfg);
        g.end_enemy_turn();
    }
    let strength = |side: Side| g.units.iter().filter(|u| u.side == side).map(|u| u.strength.max(0) as i64).sum::<i64>();
    (g.outcome, strength(Side::Player), strength(Side::Enemy))
}

fn run_matchup(player: AiKind, enemy: AiKind) -> Tally {
    let campaigns = load_all_campaigns(Path::new("campaigns")).expect("campaigns load");
    let mut t = Tally::default();
    for camp in &campaigns {
        for sc in 0..camp.scenarios.len() {
            // Battles fought by the core army alone would start almost empty without it.
            let g = GameState::new(camp.clone(), sc, None);
            if g.units.iter().filter(|u| u.side == Side::Player).count() < 3 {
                continue;
            }
            let (outcome, ps, es) = play(camp, sc, player, enemy);
            t.battles += 1;
            match outcome {
                ScenarioOutcome::MajorVictory => t.major += 1,
                ScenarioOutcome::MinorVictory => t.minor += 1,
                _ => t.defeat += 1,
            }
            t.player_strength += ps;
            t.enemy_strength += es;
        }
    }
    t
}

#[test]
#[ignore]
fn arena() {
    use AiKind::*;
    println!("\nGracz (strona ataku)  Wróg              bitwy  wielkie  zwykłe  porażki  wynik gracza  siła gracza/wroga");
    for (p, e) in [(Basic, Basic), (Basic, Tactical), (Tactical, Basic), (Tactical, Tactical)] {
        let t = run_matchup(p, e);
        println!(
            "{:<21} {:<17} {:>5}  {:>7}  {:>6}  {:>7}  {:>12.2}  {:>7}/{}",
            p.id(),
            e.id(),
            t.battles,
            t.major,
            t.minor,
            t.defeat,
            t.player_score(),
            t.player_strength,
            t.enemy_strength
        );
    }
}
