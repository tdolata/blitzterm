//! Tactical AI ("taktyczny"): plans each turn as a whole instead of moving units one by one in a
//! fixed order.
//!
//! - Order of action: units that can fire now go first (ranged fire before assaults, so the
//!   artillery strips entrenchment and pins the target), then the units with the best attacks,
//!   then everybody else.
//! - Targets: expected damage against losses, a bonus for destroying a unit, for finishing off a
//!   weakened one, for its value and for a target standing on an objective (focus of fire).
//! - Movement: every reachable hex is scored — attacks it opens, objectives to take or hold,
//!   terrain, progress towards the goal, and the danger of the enemies that can reach it next turn;
//!   worn-out units weigh danger more and fall back, ranged units keep out of contact.
//! - Objectives: own victory hexes under threat keep a garrison that digs in.
//! - Recruitment: the unit type that suits the enemy's composition, placed at the mobilisation
//!   point nearest the front.
//!
//! The same executor carries out the orders of the language-model commander ([`Intent`]).
//! Every choice is deterministic (ties broken by map position), so a battle replays identically.

use super::{opponent, sorted_hexes, AiStepResult};
use crate::data::{UnitClass, UnitType};
use crate::game::{GameState, ScenarioOutcome, Side};
use crate::hex::Hex;
use std::collections::{HashMap, HashSet};

/// What a unit is asked to do this turn. `Auto` lets the tactical AI decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Intent {
    #[default]
    Auto,
    /// Attack this enemy unit (moving into range first if needed).
    Attack(u32),
    /// Advance towards this hex, safely where possible.
    MoveTo(Hex),
    /// Stay and dig in; fire from the spot if a good target is in range.
    Hold,
    /// Pull back away from the enemy.
    Retreat,
    /// Take ammunition and fuel.
    Resupply,
}

/// Prestige the attacker keeps for the next battles when it is not short of troops.
const ATTACKER_RESERVE: i32 = 400;

/// A scored option: (score, hex to stand on, target to attack from there with its score).
type Choice = (i32, Hex, Option<(u32, i32)>);

pub struct TacticalTurn {
    side: Side,
    recruited: bool,
    /// Units that have had their go this turn.
    done: HashSet<u32>,
    intents: HashMap<u32, Intent>,
    /// Unit type the commander wants recruited (if affordable), instead of the AI's own choice.
    recruit_type: Option<String>,
    /// A unit moved into position and attacks next step (move and attack animate separately).
    pending_attack: Option<(u32, u32)>,
    /// Units given a second go after their attack (to use kept movement or take a vacated hex).
    second_go: HashSet<u32>,
    /// Attacks made on each enemy unit this turn: further attacks on it are worth more, so the
    /// turn's fire concentrates instead of spreading.
    hits: HashMap<u32, u32>,
    /// Travel cost to a goal for a movement class, by hex (see [`travel_field`]), kept for the turn.
    fields: HashMap<(Hex, UnitClass), HashMap<Hex, i32>>,
}

impl TacticalTurn {
    pub fn new(_game: &GameState, side: Side) -> Self {
        Self::with_orders(side, HashMap::new(), None)
    }

    pub fn with_orders(side: Side, intents: HashMap<u32, Intent>, recruit_type: Option<String>) -> Self {
        Self {
            side,
            recruited: false,
            done: HashSet::new(),
            intents,
            recruit_type,
            pending_attack: None,
            second_go: HashSet::new(),
            hits: HashMap::new(),
            fields: HashMap::new(),
        }
    }

    pub fn step(&mut self, game: &mut GameState) -> AiStepResult {
        if game.outcome != ScenarioOutcome::Ongoing {
            return AiStepResult::Done;
        }
        if !self.recruited {
            self.recruited = true;
            if let Some((hex, name)) = recruit(game, self.side, self.recruit_type.as_deref()) {
                return AiStepResult::Action {
                    actor_hex: hex,
                    target_hex: None,
                    is_attack: false,
                    visible: game.is_visible_to_player(hex),
                    banner: format!("Werbunek: {}", name),
                };
            }
        }
        if let Some((uid, tid)) = self.pending_attack.take() {
            if let Some(r) = self.attack(game, uid, tid) {
                return r;
            }
        }
        // After an attack that drove the defender out, the attacker may take the hex (an overrun
        // brings another attack) or still use its kept movement: give it one more go.
        if let Some((uid, _)) = game.pending_advance {
            let own = game.unit_by_id(uid).is_some_and(|u| u.side == self.side);
            if own && self.second_go.insert(uid) {
                self.done.remove(&uid);
            }
        }
        loop {
            if game.outcome != ScenarioOutcome::Ongoing {
                return AiStepResult::Done;
            }
            let Some(uid) = self.next_unit(game) else {
                return AiStepResult::Done;
            };
            self.done.insert(uid);
            let intent = self.intents.get(&uid).copied().unwrap_or_default();
            if let Some(r) = self.act(game, uid, intent) {
                return r;
            }
        }
    }

    /// The unit to act next: those able to fire now first (ranged before close combat, the best
    /// attack first), then the rest in map order.
    fn next_unit(&self, game: &GameState) -> Option<u32> {
        game.units
            .iter()
            .filter(|u| u.side == self.side && u.strength > 0 && !self.done.contains(&u.id))
            .filter(|u| !(u.has_moved && u.has_attacked))
            .map(|u| {
                let ut = game.unit_effective_type(u);
                let best = best_target_from(game, self.side, u.id, u.pos, &self.hits).map(|(_, s)| s);
                let rank = match best {
                    Some(_) if ut.range >= 2 && !ut.is_air() => 0,
                    Some(_) => 1,
                    None => 2,
                };
                (rank, -best.unwrap_or(0), u.pos.row, u.pos.col, u.id)
            })
            .min()
            .map(|k| k.4)
    }

    fn act(&mut self, game: &mut GameState, uid: u32, intent: Intent) -> Option<AiStepResult> {
        let side = self.side;
        let foe = opponent(side);
        let unit = game.unit_by_id(uid)?.clone();
        let ut = game.unit_type(&unit.type_id).clone();
        let visible = |g: &GameState, h: Hex| g.is_visible_to_player(h);

        // Supplies first: without ammunition (or fuel on the ground) a unit is useless.
        let max_fuel = game.unit_max_fuel(&unit);
        let is_air = game.unit_is_air(&unit);
        let starving = unit.ammo <= 0 || (!is_air && max_fuel > 0 && unit.fuel <= 0);
        if (starving || intent == Intent::Resupply) && !unit.has_moved && game.resupply_unit(uid).is_ok() {
            return Some(AiStepResult::Action {
                actor_hex: unit.pos,
                target_hex: None,
                is_attack: false,
                visible: visible(game, unit.pos),
                banner: format!("{} uzupełnia zapasy", unit.name),
            });
        }

        // Badly worn units take replacements while the prestige lasts (not when ordered to attack).
        if unit.strength <= 4 && !matches!(intent, Intent::Attack(_)) && !unit.has_moved {
            if let Some(cost) = game.reinforce_cost(uid, false) {
                let prestige = side_prestige(game, side);
                if prestige >= cost && game.reinforce_unit(uid, false).is_ok() {
                    return Some(AiStepResult::Action {
                        actor_hex: unit.pos,
                        target_hex: None,
                        is_attack: false,
                        visible: visible(game, unit.pos),
                        banner: format!("{} otrzymuje uzupełnienia", unit.name),
                    });
                }
            }
        }

        // Aircraft short of fuel head for an airfield or carrier.
        if ut.is_air() && ut.fuel > 0 && unit.fuel <= ut.movement + 3 && !game.can_air_resupply(&unit) && !unit.has_moved {
            let reachable = game.reachable_for_unit(uid);
            let refuel = sorted_hexes(&reachable).into_iter().find(|&h| {
                game.is_friendly_airfield(h, side) || (ut.carrier_capable && game.is_friendly_carrier_nearby(h, side))
            });
            if let Some(dest) = refuel {
                if game.move_unit(uid, dest).is_ok() {
                    return Some(AiStepResult::Action {
                        actor_hex: dest,
                        target_hex: Some(unit.pos),
                        is_attack: false,
                        visible: visible(game, unit.pos) || visible(game, dest),
                        banner: format!("✈  {} wraca po paliwo", unit.name),
                    });
                }
            }
        }

        // Riding into contact is deadly: dismount when the enemy is close.
        if unit.embarked && game.units.iter().any(|p| p.side == foe && p.strength > 0 && p.pos.distance(unit.pos) <= 2) {
            let _ = game.toggle_embark(uid);
        }

        // Score staying and every reachable hex; pick the best.
        let unit = game.unit_by_id(uid)?.clone();
        let mut options: Vec<Hex> = vec![unit.pos];
        if !unit.has_moved && intent != Intent::Hold {
            options.extend(sorted_hexes(&game.reachable_for_unit(uid)).into_iter().filter(|&h| h != unit.pos));
        }
        let goal = match intent {
            Intent::MoveTo(h) => Some(h),
            _ => unit_goal(game, side, unit.pos),
        };
        let field = goal.map(|g| {
            &*self
                .fields
                .entry((g, ut.class))
                .or_insert_with(|| travel_field(game, side, ut.class, g))
        });
        let can_fire = !unit.has_attacked && unit.ammo > 0;
        // Taking the hex of a destroyed defender after an overrun brings another attack.
        let overrun_hex = game.pending_overrun.filter(|&(u, _)| u == uid).map(|(_, h)| h);
        let mut best: Option<Choice> = None;
        for &hex in &options {
            let fire_here = can_fire || (Some(hex) == overrun_hex && unit.ammo > 0);
            let target = if fire_here { best_target_ready(game, side, uid, hex, &self.hits) } else { None };
            let target = match intent {
                // An ordered attack goes for the named target whenever it can be reached.
                Intent::Attack(tid) if can_hit_from(game, side, uid, hex, tid) => {
                    Some((tid, target_score(game, uid, tid, &self.hits).max(0) + 80))
                }
                _ => target,
            };
            let mut score = position_score(game, side, uid, hex, goal, field, intent);
            if let Some((_, s)) = target {
                score += s.max(0);
            }
            let better = match best {
                None => true,
                Some((b, _, _)) => score > b,
            };
            if better {
                best = Some((score, hex, target));
            }
        }
        let (_, dest, target) = best?;

        // Only attacks worth making; an ordered attack accepts a worse exchange.
        let attack_floor = if matches!(intent, Intent::Attack(_)) { -15 } else { 0 };
        let target = target.filter(|&(_, s)| s >= attack_floor);

        if dest != unit.pos {
            if game.move_unit(uid, dest).is_err() {
                return None;
            }
            // Riding onto an objective does not take it: dismount there to capture it.
            let on_foreign_objective = game.objectives.get(&dest).is_some_and(|o| o.owner != Some(side));
            if on_foreign_objective && game.unit_by_id(uid).is_some_and(|u| u.embarked) {
                let _ = game.toggle_embark(uid);
            }
            if let Some((tid, _)) = target {
                self.pending_attack = Some((uid, tid));
            }
            return Some(AiStepResult::Action {
                actor_hex: dest,
                target_hex: Some(unit.pos),
                is_attack: false,
                visible: visible(game, unit.pos) || visible(game, dest),
                banner: if intent == Intent::Retreat || dest.distance(nearest_foe(game, side, dest).unwrap_or(dest)) > unit.pos.distance(nearest_foe(game, side, unit.pos).unwrap_or(unit.pos)) {
                    format!("{} zmienia pozycję", unit.name)
                } else {
                    format!("{} przemieszcza się", unit.name)
                },
            });
        }
        if let Some((tid, _)) = target {
            return self.attack(game, uid, tid);
        }
        None
    }

    /// Attacks and counts the hit on the target (for concentration of fire).
    fn attack(&mut self, game: &mut GameState, uid: u32, tid: u32) -> Option<AiStepResult> {
        let r = attack(game, uid, tid);
        if r.is_some() {
            *self.hits.entry(tid).or_insert(0) += 1;
        }
        r
    }
}

fn side_prestige(game: &GameState, side: Side) -> i32 {
    match side {
        Side::Player => game.player_prestige,
        Side::Enemy => game.enemy_prestige,
    }
}

fn attack(game: &mut GameState, uid: u32, tid: u32) -> Option<AiStepResult> {
    let att = game.unit_by_id(uid)?.clone();
    let def = game.unit_by_id(tid)?.clone();
    if att.has_attacked || att.ammo <= 0 || !game.attackable_targets(uid).contains(&tid) {
        return None;
    }
    let visible = game.is_visible_to_player(att.pos) || game.is_visible_to_player(def.pos);
    game.resolve_combat(uid, tid, false).ok()?;
    Some(AiStepResult::Action {
        actor_hex: att.pos,
        target_hex: Some(def.pos),
        is_attack: true,
        visible,
        banner: format!("⚔ {} atakuje {}!", att.name, def.name),
    })
}

/// Enemy units `side` may know about: the player's AI respects the fog of war.
fn known_foes(game: &GameState, side: Side) -> impl Iterator<Item = &crate::game::Unit> {
    let foe = opponent(side);
    let fog = side == Side::Player && game.fow_enabled;
    game.units
        .iter()
        .filter(move |u| u.side == foe && u.strength > 0)
        .filter(move |u| !fog || game.visible_hexes.contains(&u.pos))
}

fn nearest_foe(game: &GameState, side: Side, from: Hex) -> Option<Hex> {
    known_foes(game, side).map(|u| u.pos).min_by_key(|&p| (from.distance(p), p.row, p.col))
}

/// Whether unit `uid` could fire at `tid` if it stood on `from` (the engine's range rules).
fn can_hit_from(game: &GameState, side: Side, uid: u32, from: Hex, tid: u32) -> bool {
    let (Some(u), Some(t)) = (game.unit_by_id(uid), game.unit_by_id(tid)) else {
        return false;
    };
    if t.side == side || t.strength <= 0 || u.embarked {
        return false;
    }
    // Nobody fires from a boat (land units at sea).
    let ut0 = game.unit_type(&u.type_id);
    if !ut0.is_air() && ut0.class != UnitClass::Naval && game.terrain_at(from) == crate::data::TerrainType::Water {
        return false;
    }
    if side == Side::Player && game.fow_enabled && !game.visible_hexes.contains(&t.pos) && from == u.pos {
        return false;
    }
    let ut = game.unit_type(&u.type_id);
    let range = ut.range + u.hero_range_bonus();
    let d = from.distance(t.pos);
    let (att_air, def_air) = (ut.is_air(), game.unit_type(&t.type_id).is_air());
    if def_air {
        ut.can_actively_attack_air() && if att_air { d >= 1 && d <= range.max(1) } else { d <= range.max(1) }
    } else if att_air {
        d <= range.max(1)
    } else {
        d >= 1 && d <= range
    }
}

/// How good an attack by `uid` on `tid` is: expected damage against losses, with bonuses for a
/// kill, a weakened or valuable target, a target holding an objective and a target already under
/// attack this turn (`hits`: concentrated fire wears a position down).
fn target_score(game: &GameState, uid: u32, tid: u32, hits: &HashMap<u32, u32>) -> i32 {
    let Some(p) = game.preview_combat(uid, tid) else {
        return i32::MIN / 4;
    };
    let Some(def) = game.unit_by_id(tid) else {
        return i32::MIN / 4;
    };
    let dt = game.unit_type(&def.type_id);
    let mut s = p.expected_defender_loss * 12 - p.expected_attacker_loss * 10 - p.expected_support_loss * 8;
    if p.expected_defender_loss >= def.strength {
        s += 25;
    }
    if def.strength <= 4 {
        s += 6;
    }
    if game.objectives.get(&def.pos).map(|o| o.is_victory_hex).unwrap_or(false) {
        s += 10;
    }
    if p.defender_trapped {
        s += 8;
    }
    s += 10 * hits.get(&tid).copied().unwrap_or(0).min(3) as i32;
    s + dt.cost / 25
}

/// The best target unit `uid` could fire at from `from`, with its score.
fn best_target_from(game: &GameState, side: Side, uid: u32, from: Hex, hits: &HashMap<u32, u32>) -> Option<(u32, i32)> {
    if game.unit_by_id(uid)?.has_attacked {
        return None;
    }
    best_target_ready(game, side, uid, from, hits)
}

/// The best target from `from` assuming the unit may attack (e.g. after an overrun).
fn best_target_ready(game: &GameState, side: Side, uid: u32, from: Hex, hits: &HashMap<u32, u32>) -> Option<(u32, i32)> {
    let u = game.unit_by_id(uid)?;
    if u.ammo <= 0 || u.embarked {
        return None;
    }
    let mut ids: Vec<u32> = known_foes(game, side).map(|t| t.id).collect();
    ids.sort_unstable();
    ids.into_iter()
        .filter(|&tid| can_hit_from(game, side, uid, from, tid))
        .map(|tid| (tid, target_score(game, uid, tid, hits)))
        .max_by_key(|&(tid, s)| (s, std::cmp::Reverse(tid)))
}

/// The battle's victory rule is asymmetric: the player wins only by holding every victory
/// objective before the turn limit (or destroying the enemy); the enemy wins by holding out.
fn attacks(side: Side) -> bool {
    side == Side::Player
}

/// Where a unit is heading.
/// - Attacker: the nearest objective still to take, then the nearest enemy.
/// - Defender: the nearest of its own objectives the enemy threatens; objectives the attacker has
///   taken are retaken only when close by (one recaptured objective denies the whole victory);
///   with nothing threatened, the nearest enemy.
fn unit_goal(game: &GameState, side: Side, from: Hex) -> Option<Hex> {
    let mut to_take: Vec<Hex> = game
        .objectives
        .values()
        .filter(|o| o.is_victory_hex && o.owner != Some(side))
        .map(|o| o.pos)
        .collect();
    to_take.sort_by_key(|h| (from.distance(*h), h.row, h.col));
    if attacks(side) {
        return to_take.first().copied().or_else(|| nearest_foe(game, side, from));
    }
    let mut to_hold: Vec<Hex> = game
        .objectives
        .values()
        .filter(|o| o.is_victory_hex && o.owner == Some(side))
        .filter(|o| known_foes(game, side).any(|f| f.pos.distance(o.pos) <= 6))
        .map(|o| o.pos)
        .collect();
    to_hold.sort_by_key(|h| (from.distance(*h), h.row, h.col));
    if let Some(&near) = to_take.first().filter(|h| from.distance(**h) <= 4) {
        return Some(near);
    }
    to_hold.first().copied().or_else(|| nearest_foe(game, side, from))
}

/// Cost of travelling from every hex to `goal` for movement class `class` over the terrain alone
/// (units and zones of control left out): a reverse Dijkstra from the goal. Land units may also
/// go by sea: embark in one of `side`'s ports, sail, and land on any shore (embarking and landing
/// each cost a few points, so the sea is taken only when it is clearly shorter). Hexes the class
/// cannot reach are missing.
fn travel_field(game: &GameState, side: Side, class: UnitClass, goal: Hex) -> HashMap<Hex, i32> {
    use crate::data::TerrainType;
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    const EMBARK: i32 = 3;
    const LAND: i32 = 3;
    let by_sea = !class.is_air() && !matches!(class, UnitClass::Naval | UnitClass::Fortification);
    let water = |h: Hex| game.terrain_at(h) == TerrainType::Water;
    // Cost of the step from `from` into `to`, if the class can make it.
    let step = |from: Hex, to: Hex| -> Option<i32> {
        if !game.in_bounds(from) || !game.in_bounds(to) {
            return None;
        }
        if by_sea {
            match (water(from), water(to)) {
                (true, true) => return Some(1),
                (true, false) => {
                    return game.terrain_at(to).move_cost(class).filter(|_| game.is_landing_site(to, side)).map(|_| LAND)
                }
                (false, true) => return game.is_port(from, side).then_some(EMBARK),
                (false, false) => {}
            }
        }
        game.terrain_at(from).move_cost(class)?;
        game.terrain_at(to).move_cost(class)
    };
    let mut dist: HashMap<Hex, i32> = HashMap::new();
    let mut heap = BinaryHeap::new();
    dist.insert(goal, 0);
    heap.push(Reverse((0, goal.row, goal.col)));
    while let Some(Reverse((d, row, col))) = heap.pop() {
        let h = Hex::new(col, row);
        if dist.get(&h).is_some_and(|&best| d > best) {
            continue;
        }
        for n in h.neighbors() {
            // A goal the class cannot stand on (a ship's target ashore) is still approached.
            let cost = if h == goal && game.terrain_at(h).move_cost(class).is_none() {
                game.in_bounds(n).then_some(1)
            } else {
                step(n, h)
            };
            let Some(c) = cost else { continue };
            let nd = d + c;
            if dist.get(&n).is_none_or(|&best| nd < best) {
                dist.insert(n, nd);
                heap.push(Reverse((nd, n.row, n.col)));
            }
        }
    }
    dist
}

/// Attack strength `att` brings against a unit of type `target`.
fn attack_vs(att: &UnitType, target: &UnitType) -> i32 {
    if target.is_air() {
        if att.can_actively_attack_air() {
            att.air_attack
        } else {
            0
        }
    } else if target.is_hard_target {
        att.hard_attack
    } else {
        att.soft_attack
    }
}

/// Time pressure on the attacker (0 for the defender): grows as the turns run out.
fn urgency_of(game: &GameState, side: Side) -> i32 {
    let must_attack = attacks(side) && game.objectives.values().any(|o| o.is_victory_hex && o.owner != Some(side));
    if !must_attack {
        return 0;
    }
    let left = (game.max_turns as i32 - game.turn as i32).max(0);
    (8 - left).clamp(0, 6) + if game.turn as i32 >= game.major_victory_turns as i32 - 2 { 2 } else { 0 }
}

/// Value of standing on `hex` for unit `uid` (without the attack it opens).
fn position_score(
    game: &GameState,
    side: Side,
    uid: u32,
    hex: Hex,
    goal: Option<Hex>,
    field: Option<&HashMap<Hex, i32>>,
    intent: Intent,
) -> i32 {
    let Some(u) = game.unit_by_id(uid) else {
        return i32::MIN / 4;
    };
    let ut = game.unit_type(&u.type_id);
    let terrain = game.terrain_at(hex);
    let staying = hex == u.pos;
    let mut score = 0i32;
    // Time pressure: the attacker must take every objective before the turn limit and hurries more
    // as the turns run out; the defender only has to hold out.
    let must_attack = attacks(side) && game.objectives.values().any(|o| o.is_victory_hex && o.owner != Some(side));
    let urgency = urgency_of(game, side);

    // Objectives: take the enemy's, hold one's own when it is threatened.
    if let Some(o) = game.objectives.get(&hex) {
        if o.is_victory_hex && o.owner != Some(side) && ut.can_capture && !ut.is_air() {
            score += 60 + o.prestige_bonus / 5;
        } else if o.is_victory_hex && o.owner != Some(side) && !ut.is_air() {
            // A unit that cannot take the objective must not stand on it: it would block the
            // units that can.
            score -= 80;
        } else if o.is_victory_hex && o.owner == Some(side) && !ut.is_air() {
            let threatened = known_foes(game, side).any(|f| f.pos.distance(hex) <= 4);
            if threatened {
                score += 30 + if staying { 10 } else { 0 };
            }
        }
    }

    // Terrain cover (air units have none).
    if !ut.is_air() {
        score += terrain.defense_bonus() * 3;
        if staying {
            score += u.entrenchment * 2;
        }
    }

    // Progress towards the goal (or, retreating, distance from the enemy).
    if intent == Intent::Retreat {
        if let Some(f) = nearest_foe(game, side, u.pos) {
            score += (hex.distance(f) - u.pos.distance(f)) * 8;
        }
    } else if let Some(g) = goal {
        // The side that has to take objectives presses on from the start.
        let base = if must_attack { 7 } else { 4 };
        let weight = if matches!(intent, Intent::MoveTo(_)) { 10 } else { base + urgency };
        // Progress is measured along the way there (around mountains, rivers and sea), not in a
        // straight line; where the field does not reach, the straight line.
        let travel = |h: Hex| field.and_then(|f| f.get(&h).copied());
        match (travel(u.pos), travel(hex)) {
            (Some(b), Some(a)) => score += (b - a) * weight,
            _ => score += (u.pos.distance(g) - hex.distance(g)) * weight,
        }
        let after = hex.distance(g);
        if after == 0 && matches!(intent, Intent::MoveTo(_)) {
            score += 15;
        }
    }

    // Ranged units keep out of close combat.
    let adjacent_foes = known_foes(game, side).filter(|f| f.pos.distance(hex) == 1).count() as i32;
    if ut.range >= 2 && !ut.is_air() && adjacent_foes > 0 {
        score -= 20 * adjacent_foes;
    }

    // Danger: the firepower of enemies that can reach this hex next turn, against our cover.
    let mut threat = 0i32;
    for f in known_foes(game, side) {
        let ft = game.unit_type(&f.type_id);
        let reach = ft.movement.max(0) + ft.range.max(1);
        if f.pos.distance(hex) <= reach {
            threat += f.strength * attack_vs(ft, ut);
        }
    }
    let close = ut.close_defense.max(ut.defense);
    let def = if terrain.defense_bonus() >= 2 { close } else { ut.defense };
    let cover = def + if ut.is_air() { 0 } else { terrain.defense_bonus() } + if staying { u.entrenchment } else { 0 } + 3;
    let fragility = match u.strength {
        s if s <= 3 => 3,
        s if s <= 6 => 2,
        _ => 1,
    };
    let danger_weight = if intent == Intent::Retreat { 3 } else { 1 };
    // An attacker short of time accepts more risk.
    let caution = if must_attack { 4 } else { 3 } + urgency;
    score -= threat * fragility * danger_weight / (cover * caution).max(1);

    score
}


/// Recruits one unit for `side` if it can afford one: the requested type, or the type that suits
/// the enemy's composition best for its price, at the mobilisation point nearest the front.
fn recruit(game: &mut GameState, side: Side, requested: Option<&str>) -> Option<(Hex, String)> {
    let mut hexes = game.available_deploy_hexes(side);
    if hexes.is_empty() {
        return None;
    }
    hexes.sort_by_key(|&h| {
        let d = nearest_foe(game, side, h).map(|f| h.distance(f)).unwrap_or(99);
        (d, h.row, h.col)
    });
    // Do not drop a fresh unit right next to the enemy if a safer point exists.
    let hex = hexes
        .iter()
        .copied()
        .find(|&h| nearest_foe(game, side, h).map(|f| h.distance(f) >= 2).unwrap_or(true))
        .unwrap_or(hexes[0]);

    // The attacker keeps a reserve for the campaign (replacements and upgrades between battles)
    // and spends it only when its ground forces are not half as strong again as the enemy's.
    let own: i32 = game
        .units
        .iter()
        .filter(|u| u.side == side && u.strength > 0 && !game.unit_is_air(u))
        .map(|u| u.strength)
        .sum();
    // Only the enemies this side can see count (the fog of war).
    let theirs: i32 = known_foes(game, side).filter(|u| !game.unit_is_air(u)).map(|u| u.strength).sum();
    let short = own * 2 < theirs * 3;
    // A recruit the commander asked for is bought whatever the reserve.
    let keep = if attacks(side) && !short && requested.is_none() { ATTACKER_RESERVE } else { 0 };
    let prestige = side_prestige(game, side) - keep;
    let foes: Vec<&UnitType> = known_foes(game, side).map(|u| game.unit_type(&u.type_id)).collect();
    let hard_share = if foes.is_empty() {
        0.0
    } else {
        foes.iter().filter(|t| t.is_hard_target).count() as f32 / foes.len() as f32
    };
    let mut candidates: Vec<(String, String, i32, f32)> = game
        .purchasable_units(side)
        .into_iter()
        .filter(|t| t.cost <= prestige && !t.is_air())
        .map(|t| {
            let attack = t.soft_attack as f32 * (1.0 - hard_share) + t.hard_attack as f32 * hard_share;
            let worth = attack * 2.0 + t.defense as f32 + t.close_defense as f32 + t.movement as f32;
            (t.id.clone(), t.name.clone(), t.cost, worth / (t.cost as f32).sqrt())
        })
        .collect();
    candidates.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    let choice = requested
        .and_then(|r| candidates.iter().find(|c| c.0 == r).cloned())
        .or_else(|| candidates.first().cloned())?;
    game.purchase_unit(side, &choice.0, hex).ok()?;
    Some((hex, choice.1))
}
