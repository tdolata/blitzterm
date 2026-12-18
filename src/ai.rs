use crate::game::{GameState, ScenarioOutcome, Side};
use crate::hex::Hex;
use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub enum AiStepResult {
    Action {
        actor_hex: Hex,
        target_hex: Option<Hex>,
        is_attack: bool,
        visible: bool,
        banner: String,
    },
    Done,
}

/// Drives the Enemy AI turn one tactical action at a time so the UI can animate it.
pub struct AiTurnRunner {
    recruited: bool,
    queue: VecDeque<u32>,
    /// Optional follow-up attack for a unit that just moved into attack position.
    pending_attack: Option<(u32, u32)>,
}

impl AiTurnRunner {
    pub fn new(game: &GameState) -> Self {
        let queue: VecDeque<u32> = game
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy && u.strength > 0)
            .map(|u| u.id)
            .collect();
        Self {
            recruited: false,
            queue,
            pending_attack: None,
        }
    }

    /// Advances the AI by one visible or logical action.
    pub fn step(&mut self, game: &mut GameState) -> AiStepResult {
        if game.outcome != ScenarioOutcome::Ongoing {
            return AiStepResult::Done;
        }

        // 1. Recruitment step at start of AI turn
        if !self.recruited {
            self.recruited = true;
            if let Some((hex, name)) = ai_recruit(game) {
                let visible = game.is_visible_to_player(hex);
                return AiStepResult::Action {
                    actor_hex: hex,
                    target_hex: None,
                    is_attack: false,
                    visible,
                    banner: format!("Wróg werbuje: {}", name),
                };
            }
        }

        // 2. Pending follow-up attack after a move (so move and attack animate as two distinct steps!)
        if let Some((uid, target_id)) = self.pending_attack.take() {
            if let (Some(att), Some(def)) = (
                game.unit_by_id(uid).cloned(),
                game.unit_by_id(target_id).cloned(),
            ) {
                if !att.has_attacked && att.ammo > 0 {
                    let visible =
                        game.is_visible_to_player(att.pos) || game.is_visible_to_player(def.pos);
                    if game.resolve_combat(uid, target_id, false).is_ok() {
                        return AiStepResult::Action {
                            actor_hex: att.pos,
                            target_hex: Some(def.pos),
                            is_attack: true,
                            visible,
                            banner: format!("⚔ {} atakuje {}!", att.name, def.name),
                        };
                    }
                }
            }
        }

        // 3. Process next enemy unit in queue
        while let Some(uid) = self.queue.pop_front() {
            if game.outcome != ScenarioOutcome::Ongoing {
                return AiStepResult::Done;
            }
            let Some(unit) = game.unit_by_id(uid).cloned() else {
                continue;
            };
            if unit.has_moved && unit.has_attacked {
                continue;
            }

            // Resupply if out of ammo or ground vehicle out of fuel
            let max_fuel = game.unit_max_fuel(&unit);
            let is_air_unit = game.unit_is_air(&unit);
            if unit.ammo <= 0 || (!is_air_unit && max_fuel > 0 && unit.fuel <= 0) {
                if game.resupply_unit(uid).is_ok() {
                    let visible = game.is_visible_to_player(unit.pos);
                    return AiStepResult::Action {
                        actor_hex: unit.pos,
                        target_hex: None,
                        is_attack: false,
                        visible,
                        banner: if unit.ammo <= 0 {
                            format!("{} uzupełnia amunicję", unit.name)
                        } else {
                            format!("⛽ {} tankuje paliwo", unit.name)
                        },
                    };
                }
                continue;
            }

            // If AI unit is currently embarked and close to a player unit, dismount before fighting!
            if unit.embarked {
                let near_player = game
                    .units
                    .iter()
                    .any(|p| p.side == Side::Player && p.strength > 0 && p.pos.distance(unit.pos) <= 2);
                if near_player {
                    let _ = game.toggle_embark(uid);
                }
            }

            // Reinforce if badly wounded and affordable
            if unit.strength <= 5 {
                if let Some(cost) = game.reinforce_cost(uid, false) {
                    if game.enemy_prestige >= cost && game.reinforce_unit(uid, false).is_ok() {
                        let visible = game.is_visible_to_player(unit.pos);
                        return AiStepResult::Action {
                            actor_hex: unit.pos,
                            target_hex: None,
                            is_attack: false,
                            visible,
                            banner: format!("{} otrzymuje uzupełnienia", unit.name),
                        };
                    }
                }
            }

            // Attack from current position if a favorable target is in range
            if let Some((target_id, score)) = best_attack_from_current(game, uid) {
                if score >= 0 {
                    if let Some(def) = game.unit_by_id(target_id).cloned() {
                        let visible = game.is_visible_to_player(unit.pos)
                            || game.is_visible_to_player(def.pos);
                        if game.resolve_combat(uid, target_id, false).is_ok() {
                            return AiStepResult::Action {
                                actor_hex: unit.pos,
                                target_hex: Some(def.pos),
                                is_attack: true,
                                visible,
                                banner: format!("⚔ {} atakuje {}!", unit.name, def.name),
                            };
                        }
                    }
                    continue;
                }
            }

            // Evaluate reachable hexes
            let reachable = game.reachable_for_unit(uid);
            if reachable.is_empty() {
                continue;
            }

            // Air fuel safety: if low on fuel, return to nearest friendly Airfield or Carrier!
            let ut_info = game.unit_type(&unit.type_id).clone();
            if ut_info.is_air()
                && ut_info.fuel > 0
                && unit.fuel <= ut_info.movement + 3
                && !game.can_air_resupply(&unit)
            {
                let refuel_hex = sorted_hexes(&reachable).into_iter().find(|&h| {
                    game.is_friendly_airfield(h, Side::Enemy)
                        || (ut_info.carrier_capable
                            && game.is_friendly_carrier_nearby(h, Side::Enemy))
                });
                if let Some(dest) = refuel_hex {
                    let from_pos = unit.pos;
                    if game.move_unit(uid, dest).is_ok() {
                        let visible = game.is_visible_to_player(from_pos)
                            || game.is_visible_to_player(dest);
                        return AiStepResult::Action {
                            actor_hex: dest,
                            target_hex: Some(from_pos),
                            is_attack: false,
                            visible,
                            banner: format!("✈  {} wraca na lotnisko po paliwo", unit.name),
                        };
                    }
                    continue;
                }
            }

            let unit_range = ut_info.range;
            let can_capture = ut_info.can_capture && !ut_info.is_air();

            // Capture a player objective directly if reachable
            if can_capture {
                if let Some(cap_hex) = sorted_hexes(&reachable).into_iter().find(|&h| {
                    game.objectives
                        .get(&h)
                        .map(|o| o.owner != Some(Side::Enemy))
                        .unwrap_or(false)
                }) {
                    let from_pos = unit.pos;
                    if game.move_unit(uid, cap_hex).is_ok() {
                        if game.unit_by_id(uid).map(|u| u.embarked).unwrap_or(false) {
                            let _ = game.toggle_embark(uid);
                        }
                        if let Some((tid, score)) = best_attack_from_current(game, uid) {
                            if score >= -5 {
                                self.pending_attack = Some((uid, tid));
                            }
                        }
                        let visible = game.is_visible_to_player(from_pos)
                            || game.is_visible_to_player(cap_hex);
                        return AiStepResult::Action {
                            actor_hex: cap_hex,
                            target_hex: Some(from_pos),
                            is_attack: false,
                            visible,
                            banner: format!("⚑ {} zajmuje pozycję!", unit.name),
                        };
                    }
                    continue;
                }
            }

            // Move into attack range of a player unit
            let player_units: Vec<(u32, Hex)> = game
                .units
                .iter()
                .filter(|u| u.side == Side::Player && u.strength > 0)
                .map(|u| (u.id, u.pos))
                .collect();

            let mut best_move_attack: Option<(Hex, u32, i32)> = None;
            for hex in sorted_hexes(&reachable) {
                for &(pid, ppos) in &player_units {
                    let d = hex.distance(ppos);
                    if d >= 1 && d <= unit_range {
                        let terrain_bonus = game.terrain_at(hex).defense_bonus();
                        let score = terrain_bonus * 2 - d;
                        if best_move_attack.map(|b| score > b.2).unwrap_or(true) {
                            best_move_attack = Some((hex, pid, score));
                        }
                    }
                }
            }

            if let Some((dest, target_id, _)) = best_move_attack {
                let from_pos = unit.pos;
                if game.move_unit(uid, dest).is_ok() {
                    if game.unit_by_id(uid).map(|u| u.embarked).unwrap_or(false) {
                        let _ = game.toggle_embark(uid);
                    }
                    if let Some(preview) = game.preview_combat(uid, target_id) {
                        if preview.expected_defender_loss
                            >= preview.expected_attacker_loss.saturating_sub(1)
                        {
                            self.pending_attack = Some((uid, target_id));
                        }
                    }
                    let visible =
                        game.is_visible_to_player(from_pos) || game.is_visible_to_player(dest);
                    return AiStepResult::Action {
                        actor_hex: dest,
                        target_hex: Some(from_pos),
                        is_attack: false,
                        visible,
                        banner: format!("{} przemieszcza się do ataku", unit.name),
                    };
                }
                continue;
            }

            // Advance toward nearest objective or threat
            if let Some(goal_hex) = find_ai_goal(game, unit.pos) {
                let cur_dist = unit.pos.distance(goal_hex);
                let best_hex = sorted_hexes(&reachable)
                    .into_iter()
                    .min_by_key(|&h| (h.distance(goal_hex), -game.terrain_at(h).defense_bonus()));
                if let Some(dest) = best_hex {
                    if dest.distance(goal_hex) < cur_dist {
                        let from_pos = unit.pos;
                        if game.move_unit(uid, dest).is_ok() {
                            // Dismount immediately if an embarked AI unit ended close to player forces
                            if game.unit_by_id(uid).map(|u| u.embarked).unwrap_or(false) {
                                let near_player = game.units.iter().any(|p| {
                                    p.side == Side::Player && p.strength > 0 && p.pos.distance(dest) <= 2
                                });
                                if near_player {
                                    let _ = game.toggle_embark(uid);
                                }
                            }
                            let visible = game.is_visible_to_player(from_pos)
                                || game.is_visible_to_player(dest);
                            return AiStepResult::Action {
                                actor_hex: dest,
                                target_hex: Some(from_pos),
                                is_attack: false,
                                visible,
                                banner: format!("{} maszeruje naprzód", unit.name),
                            };
                        }
                    }
                }
            }
        }

        AiStepResult::Done
    }
}

/// Executes the entire Enemy AI turn synchronously (used by tests and instant skip).
#[allow(dead_code)]
pub fn run_enemy_turn(game: &mut GameState) {
    let mut runner = AiTurnRunner::new(game);
    while !matches!(runner.step(game), AiStepResult::Done) {}
    game.end_enemy_turn();
}

fn best_attack_from_current(game: &GameState, uid: u32) -> Option<(u32, i32)> {
    let targets = game.attackable_targets(uid);
    let mut best: Option<(u32, i32)> = None;
    for tid in targets {
        if let Some(p) = game.preview_combat(uid, tid) {
            let def_str = game.unit_by_id(tid).map(|u| u.strength).unwrap_or(10);
            let kill_bonus = if p.expected_defender_loss >= def_str {
                20
            } else {
                0
            };
            let score = p.expected_defender_loss * 12 - p.expected_attacker_loss * 10 + kill_bonus;
            if best.map(|b| score > b.1).unwrap_or(true) {
                best = Some((tid, score));
            }
        }
    }
    best
}

fn find_ai_goal(game: &GameState, from: Hex) -> Option<Hex> {
    let mut targets: Vec<Hex> = game
        .objectives
        .values()
        .filter(|o| o.is_victory_hex && o.owner == Some(Side::Player))
        .map(|o| o.pos)
        .collect();

    if targets.is_empty() {
        targets = game
            .units
            .iter()
            .filter(|u| u.side == Side::Player && u.strength > 0)
            .map(|u| u.pos)
            .collect();
    }

    // Ties broken by map position, never by hash-map order.
    targets.into_iter().min_by_key(|&h| (from.distance(h), h.row, h.col))
}

/// Reachable hexes in map order: the AI's choices must not depend on hash-map iteration order,
/// otherwise a loaded game (or the same game replayed) would go differently.
fn sorted_hexes<V>(reachable: &std::collections::HashMap<Hex, V>) -> Vec<Hex> {
    let mut hexes: Vec<Hex> = reachable.keys().copied().collect();
    hexes.sort_by_key(|h| (h.row, h.col));
    hexes
}

fn ai_recruit(game: &mut GameState) -> Option<(Hex, String)> {
    let deploy_hexes = game.available_deploy_hexes(Side::Enemy);
    if deploy_hexes.is_empty() {
        return None;
    }
    let affordable: Vec<(String, String, i32)> = game
        .purchasable_units(Side::Enemy)
        .into_iter()
        .filter(|ut| ut.cost <= game.enemy_prestige)
        .map(|ut| (ut.id.clone(), ut.name.clone(), ut.cost))
        .collect();

    if let Some((type_id, name, _)) = affordable.into_iter().max_by_key(|(_, _, cost)| *cost) {
        let hex = deploy_hexes[0];
        if game.purchase_unit(Side::Enemy, &type_id, hex).is_ok() {
            return Some((hex, name));
        }
    }
    None
}
