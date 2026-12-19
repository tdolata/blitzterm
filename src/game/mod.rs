mod combat;
mod logistics;
mod movement;
#[cfg(test)]
mod tests;

use crate::data::{LoadedCampaign, ScenarioDef, TerrainType, UnitClass, UnitType, Weather};
use crate::hex::{reachable_hexes, Hex};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Player,
    Enemy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeroKind {
    Attack,
    Defense,
    Initiative,
    Movement,
    Spotting,
    Range,
}

impl HeroKind {
    pub fn label(self) -> &'static str {
        match self {
            HeroKind::Attack => "Mistrz Natarcia (+2 ⚔ )",
            HeroKind::Defense => "Żelazna Obrona (+2 🛡 )",
            HeroKind::Initiative => "Błyskawiczny Zmysł (+2 ⚡)",
            HeroKind::Movement => "Szybki Manewr (+1 🥾)",
            HeroKind::Spotting => "Sokole Oko (+1 👀)",
            HeroKind::Range => "Mistrz Ognia (+1 🎯)",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            HeroKind::Attack => "+2 ⚔ ",
            HeroKind::Defense => "+2 🛡 ",
            HeroKind::Initiative => "+2 ⚡",
            HeroKind::Movement => "+1 🥾",
            HeroKind::Spotting => "+1 👀",
            HeroKind::Range => "+1 🎯",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreUnit {
    pub type_id: String,
    pub name: String,
    pub strength: i32,
    pub experience: i32,
    #[serde(default)]
    pub transport_id: Option<String>,
    #[serde(default)]
    pub heroes: Vec<HeroKind>,
}

impl CoreUnit {
    pub fn stars(&self) -> i32 {
        (self.experience / 100).clamp(0, 5)
    }

    pub fn max_overstrength(&self) -> i32 {
        10 + self.stars()
    }
}

pub fn upgrade_cost(from: &UnitType, to: &UnitType) -> i32 {
    (to.cost - from.cost).max(0) + 40
}

pub fn overstrength_step_cost(ut: &UnitType) -> i32 {
    (((ut.cost as f64) / 10.0).ceil() as i32 * 2).max(15)
}

fn default_true_core() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub type_id: String,
    pub side: Side,
    pub name: String,
    pub pos: Hex,
    pub strength: i32,
    pub ammo: i32,
    pub experience: i32,
    pub entrenchment: i32,
    pub has_moved: bool,
    pub has_attacked: bool,
    pub suppressed: i32,
    #[serde(default = "default_true_core")]
    pub is_core: bool,
    #[serde(default)]
    pub movement_left: i32,
    #[serde(default)]
    pub fuel: i32,
    #[serde(default)]
    pub transport_id: Option<String>,
    #[serde(default)]
    pub embarked: bool,
    #[serde(default)]
    pub heroes: Vec<HeroKind>,
    #[serde(default)]
    pub has_overrun: bool,
    /// Movement points used up by forced retreats since the unit's own last turn; they are missing
    /// from its next turn (and a unit with none left surrenders instead of retreating).
    #[serde(default)]
    pub retreat_spent: i32,
}

impl Unit {
    pub fn stars(&self) -> i32 {
        (self.experience / 100).clamp(0, 5)
    }

    pub fn hero_attack_bonus(&self) -> i32 {
        self.heroes.iter().filter(|&&h| h == HeroKind::Attack).count() as i32 * 2
    }

    pub fn hero_defense_bonus(&self) -> i32 {
        self.heroes.iter().filter(|&&h| h == HeroKind::Defense).count() as i32 * 2
    }

    pub fn hero_initiative_bonus(&self) -> i32 {
        self.heroes.iter().filter(|&&h| h == HeroKind::Initiative).count() as i32 * 2
    }

    pub fn hero_movement_bonus(&self) -> i32 {
        self.heroes.iter().filter(|&&h| h == HeroKind::Movement).count() as i32
    }

    pub fn hero_spotting_bonus(&self) -> i32 {
        self.heroes.iter().filter(|&&h| h == HeroKind::Spotting).count() as i32
    }

    pub fn hero_range_bonus(&self) -> i32 {
        self.heroes.iter().filter(|&&h| h == HeroKind::Range).count() as i32
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Objective {
    pub pos: Hex,
    pub name: String,
    pub owner: Option<Side>,
    pub is_victory_hex: bool,
    pub is_deploy_hex: bool,
    pub prestige_bonus: i32,
    pub captured_by_player: bool,
    pub captured_by_enemy: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CombatPreview {
    pub attacker_id: u32,
    pub defender_id: u32,
    pub expected_attacker_loss: i32,
    pub expected_defender_loss: i32,
    pub expected_support_loss: i32,
    pub support_artillery_id: Option<u32>,
    pub retaliates: bool,
    pub terrain_bonus: i32,
    pub entrenchment: i32,
    pub defender_trapped: bool,
    pub attacker_aura: i32,
    pub defender_aura: i32,
    pub rugged_defense_chance: i32,
    pub can_overrun: bool,
    pub engineer_assault: bool,
}

/// Difficulty of a campaign: how long its battles last. Every battle's turn limit and the
/// deadline for a major victory are its scenario's values (the medium level) times the factor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Difficulty {
    Easy,
    #[default]
    Medium,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

    /// Multiplier of the scenarios' turn limits.
    pub fn factor(self) -> f64 {
        match self {
            Difficulty::Easy => 2.5,
            Difficulty::Medium => 1.0,
            Difficulty::Hard => 0.6,
        }
    }

    /// `base` turns at this difficulty (at least one).
    pub fn turns(self, base: u32) -> u32 {
        ((base as f64 * self.factor()).round() as u32).max(1)
    }

    pub fn id(self) -> &'static str {
        match self {
            Difficulty::Easy => "latwy",
            Difficulty::Medium => "sredni",
            Difficulty::Hard => "trudny",
        }
    }

    pub fn from_id(s: &str) -> Option<Difficulty> {
        Difficulty::ALL.into_iter().find(|d| d.id() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Łatwy",
            Difficulty::Medium => "Średni",
            Difficulty::Hard => "Trudny",
        }
    }

    /// One sentence for the campaign start window.
    pub fn describe(self) -> &'static str {
        match self {
            Difficulty::Easy => "Bitwy trwają 2,5 raza dłużej: jest czas na manewr, uzupełnienia i błędy.",
            Difficulty::Medium => "Czas na zdobycie celów jest napięty; każda tura się liczy.",
            Difficulty::Hard => "Bitwy są o 40% krótsze: zdąży tylko śmiałe i dobrze zgrane natarcie.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScenarioOutcome {
    Ongoing,
    MajorVictory,
    MinorVictory,
    Defeat,
}

#[derive(Debug, Clone)]
pub struct UndoMove {
    pub unit_id: u32,
    pub from: Hex,
    pub to: Hex,
    pub prev_entrenchment: i32,
    pub prev_movement_left: i32,
    pub prev_has_moved: bool,
    pub prev_objective: Option<Objective>,
    pub prev_player_prestige: i32,
    pub prev_fuel: i32,
    pub prev_embarked: bool,
    pub prev_has_attacked: bool,
}

/// Serde adapter writing a `u64` as the `i64` with the same bits (and reading it back).
/// Old saves only ever held values up to `i64::MAX`, which read back unchanged.
mod u64_as_i64 {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i64(*v as i64)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        i64::deserialize(d).map(|v| v as u64)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedBattleState {
    pub scenario_index: usize,
    pub turn: u32,
    pub active_side: Side,
    pub player_prestige: i32,
    pub enemy_prestige: i32,
    pub fow_enabled: bool,
    pub outcome: ScenarioOutcome,
    /// Stored as a signed 64-bit integer with the same bits: TOML integers are signed, so a state
    /// above `i64::MAX` could not be written at all (saves failed about half of the time).
    #[serde(with = "u64_as_i64")]
    pub rng_state: u64,
    pub next_unit_id: u32,
    pub units: Vec<Unit>,
    pub objectives: Vec<Objective>,
    pub explored_hexes: Vec<Hex>,
    pub log: Vec<String>,
    #[serde(default)]
    pub weather: Weather,
    #[serde(default)]
    pub next_weather: Weather,
    #[serde(default)]
    pub deployment_phase: bool,
    #[serde(default)]
    pub deployment_hexes: Vec<Hex>,
    #[serde(default)]
    pub preserved_core: Vec<CoreUnit>,
}

pub struct GameState {
    pub campaign: LoadedCampaign,
    pub scenario_index: usize,
    pub scenario: ScenarioDef,
    pub width: usize,
    pub height: usize,
    pub terrain: Vec<Vec<TerrainType>>,
    pub objectives: HashMap<Hex, Objective>,
    pub units: Vec<Unit>,
    pub preserved_core: Vec<CoreUnit>,
    pub next_unit_id: u32,
    pub turn: u32,
    pub max_turns: u32,
    pub major_victory_turns: u32,
    pub active_side: Side,
    pub player_prestige: i32,
    pub enemy_prestige: i32,
    pub prestige_per_turn: i32,
    pub visible_hexes: HashSet<Hex>,
    pub explored_hexes: HashSet<Hex>,
    pub fow_enabled: bool,
    pub weather: Weather,
    pub next_weather: Weather,
    pub deployment_phase: bool,
    pub deployment_hexes: HashSet<Hex>,
    pub outcome: ScenarioOutcome,
    pub log: Vec<String>,
    pub last_move: Option<UndoMove>,
    /// Optional 1-hex free advance into a hex just vacated by a retreating/destroyed defender after close combat.
    pub pending_advance: Option<(u32, Hex)>,
    /// The pending advance is an overrun: entering the hex grants another attack.
    pub pending_overrun: Option<(u32, Hex)>,
    rng_state: u64,
}

/// Movement points of the sea transport that carries land units over water (boats, landing
/// craft, dropships): the same for every unit and epoch.
pub const SEA_TRANSPORT_MOVE: i32 = 5;

impl GameState {
    /// Returns the active visual theme for the current scenario (per-scenario override or campaign default).
    pub fn active_theme(&self) -> crate::data::CampaignTheme {
        self.scenario.theme.unwrap_or(self.campaign.meta.theme)
    }

    #[allow(dead_code)]
    pub fn new(campaign: LoadedCampaign, scenario_index: usize, carry_prestige: Option<i32>) -> Self {
        Self::new_with_core(campaign, scenario_index, None, carry_prestige)
    }

    pub fn new_with_core(
        campaign: LoadedCampaign,
        scenario_index: usize,
        core_army: Option<&[CoreUnit]>,
        carry_prestige: Option<i32>,
    ) -> Self {
        let scenario = campaign.scenarios[scenario_index].clone();
        let height = scenario.map.len();
        let width = scenario.map.iter().map(|r| r.chars().count()).max().unwrap_or(0);

        let mut terrain = vec![vec![TerrainType::Clear; width]; height];
        for (r, line) in scenario.map.iter().enumerate() {
            for (c, ch) in line.chars().enumerate() {
                if c < width {
                    terrain[r][c] = TerrainType::from_char(ch);
                }
            }
        }

        let player_faction_id = &campaign.meta.player_faction.id;
        let enemy_faction_id = &campaign.meta.enemy_faction.id;

        let mut objectives = HashMap::new();
        for obj in &scenario.objectives {
            let owner = if obj.owner == *player_faction_id {
                Some(Side::Player)
            } else if obj.owner == *enemy_faction_id {
                Some(Side::Enemy)
            } else {
                None
            };
            let pos = Hex::new(obj.col, obj.row);
            objectives.insert(
                pos,
                Objective {
                    pos,
                    name: obj.name.clone(),
                    owner,
                    is_victory_hex: obj.is_victory_hex,
                    is_deploy_hex: obj.is_deploy_hex,
                    prestige_bonus: obj.prestige_bonus,
                    captured_by_player: owner == Some(Side::Player),
                    captured_by_enemy: owner == Some(Side::Enemy),
                },
            );
        }

        let mut units = Vec::new();
        let mut next_unit_id = 1;

        let use_core = scenario.deploy_core_army && core_army.map(|c| !c.is_empty()).unwrap_or(false);
        let preserved_core = if !scenario.deploy_core_army {
            core_army.map(|c| c.to_vec()).unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut player_slots: Vec<Hex> = Vec::new();

        for u in &scenario.units {
            let side = if u.faction == *player_faction_id {
                Side::Player
            } else {
                Side::Enemy
            };
            // When deploying a carried-over Core Army, core scenario placements become deployment slots,
            // while auxiliary (is_core == false) player units still deploy as scenario-specific support!
            if side == Side::Player && use_core && u.is_core {
                player_slots.push(Hex::new(u.col, u.row));
                continue;
            }
            let ut = campaign.unit_types.get(&u.unit_type);
            let ammo = ut.map(|t| t.ammo).unwrap_or(6);
            let mov = ut.map(|t| t.movement).unwrap_or(3);
            let tr_fuel = u
                .transport
                .as_deref()
                .and_then(|tid| campaign.unit_types.get(tid))
                .map(|t| t.fuel)
                .unwrap_or(0);
            let fuel = ut.map(|t| t.fuel).unwrap_or(0).max(tr_fuel);
            let default_name = ut.map(|t| t.name.clone()).unwrap_or_else(|| u.unit_type.clone());
            units.push(Unit {
                id: next_unit_id,
                type_id: u.unit_type.clone(),
                side,
                name: if u.name.is_empty() {
                    default_name
                } else {
                    u.name.clone()
                },
                pos: Hex::new(u.col, u.row),
                strength: u.strength.clamp(1, 15),
                ammo,
                experience: u.experience,
                entrenchment: if u.embarked { 0 } else { u.entrenchment },
                has_moved: false,
                has_attacked: false,
                suppressed: 0,
                is_core: side == Side::Player && u.is_core,
                movement_left: mov,
                fuel,
                transport_id: u.transport.clone(),
                embarked: u.embarked && u.transport.is_some(),
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
            });
            next_unit_id += 1;
        }

        // Deploy carried-over Core Army units onto player slots (and nearby free hexes if core is larger)
        if use_core {
            if let Some(core) = core_army {
                let mut occupied: HashSet<Hex> = units.iter().map(|u| u.pos).collect();
                let anchor = player_slots
                    .first()
                    .copied()
                    .or_else(|| {
                        objectives
                            .values()
                            .filter(|o| o.owner == Some(Side::Player) && o.is_deploy_hex)
                            .map(|o| o.pos)
                            .min_by_key(|h| (h.row, h.col))
                    })
                    .unwrap_or(Hex::new(1, 1));

                for (i, cu) in core.iter().enumerate() {
                    let ut = campaign.unit_types.get(&cu.type_id);
                    let ammo = ut.map(|t| t.ammo).unwrap_or(6);
                    let mov = ut.map(|t| t.movement).unwrap_or(3);
                    let class = ut.map(|t| t.class).unwrap_or(UnitClass::Infantry);

                    // A slot designed for another class may be impassable for this core unit
                    // (e.g. a river slot for an artillery piece) — fall back to the nearest valid hex.
                    // (Immobile fortifications have no move cost anywhere; they just need dry land.)
                    let can_stand = |t: TerrainType| {
                        if class == UnitClass::Fortification {
                            t != TerrainType::Water
                        } else {
                            t.move_cost(class).is_some()
                        }
                    };
                    let slot_ok = i < player_slots.len()
                        && !occupied.contains(&player_slots[i])
                        && can_stand(terrain[player_slots[i].row as usize][player_slots[i].col as usize]);
                    let pos = if slot_ok {
                        player_slots[i]
                    } else {
                        // Find nearest free passable hex to anchor
                        let mut found = anchor;
                        'search: for radius in 0..=6 {
                            for h in anchor.hexes_in_range(radius, |h| {
                                h.col >= 0
                                    && h.row >= 0
                                    && (h.col as usize) < width
                                    && (h.row as usize) < height
                            }) {
                                if !occupied.contains(&h)
                                    && can_stand(terrain[h.row as usize][h.col as usize])
                                {
                                    found = h;
                                    break 'search;
                                }
                            }
                        }
                        found
                    };

                    occupied.insert(pos);
                    let tr_fuel = cu
                        .transport_id
                        .as_deref()
                        .and_then(|tid| campaign.unit_types.get(tid))
                        .map(|t| t.fuel)
                        .unwrap_or(0);
                    let fuel = campaign
                        .unit_types
                        .get(&cu.type_id)
                        .map(|t| t.fuel)
                        .unwrap_or(0)
                        .max(tr_fuel);
                    let hero_mov: i32 = cu.heroes.iter().filter(|&&h| h == HeroKind::Movement).count() as i32;
                    units.push(Unit {
                        id: next_unit_id,
                        type_id: cu.type_id.clone(),
                        side: Side::Player,
                        name: cu.name.clone(),
                        pos,
                        strength: cu.strength.clamp(1, 15),
                        ammo,
                        experience: cu.experience,
                        entrenchment: 0,
                        has_moved: false,
                        has_attacked: false,
                        suppressed: 0,
                        is_core: true,
                        movement_left: if mov > 0 { mov + hero_mov } else { 0 },
                        fuel,
                        transport_id: cu.transport_id.clone(),
                        embarked: false,
                        heroes: cu.heroes.clone(),
                        has_overrun: false,
                retreat_spent: 0,
                    });
                    next_unit_id += 1;
                }
            }
        }

        // Build deployment zone: all initial player unit hexes + friendly deploy objectives + adjacent passable hexes
        let mut deployment_hexes: HashSet<Hex> = HashSet::new();
        for &h in &player_slots {
            deployment_hexes.insert(h);
        }
        for u in &units {
            if u.side == Side::Player {
                deployment_hexes.insert(u.pos);
            }
        }
        for o in objectives.values() {
            if o.owner == Some(Side::Player) && o.is_deploy_hex {
                deployment_hexes.insert(o.pos);
                for nb in o.pos.neighbors() {
                    if nb.col >= 0
                        && nb.row >= 0
                        && (nb.col as usize) < width
                        && (nb.row as usize) < height
                        && terrain[nb.row as usize][nb.col as usize] != TerrainType::Water
                    {
                        deployment_hexes.insert(nb);
                    }
                }
            }
        }

        let player_prestige = carry_prestige.unwrap_or(scenario.player_prestige);
        let max_turns = scenario.max_turns;
        let major_victory_turns = scenario.major_victory_turns;
        let enemy_prestige = scenario.enemy_prestige;
        let prestige_per_turn = scenario.prestige_per_turn;
        let init_rng = 0x9E37_79B9_7F4A_7C15
            ^ (scenario_index as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let weather = scenario.weather;
        let next_weather = if let Some(ev) = scenario.weather_events.iter().find(|e| e.turn == 2) {
            ev.weather
        } else if scenario.weather_changes {
            weather.next_forecast(init_rng)
        } else {
            weather
        };

        let mut state = Self {
            campaign,
            scenario_index,
            scenario,
            width,
            height,
            terrain,
            objectives,
            units,
            preserved_core,
            next_unit_id,
            turn: 1,
            max_turns,
            major_victory_turns,
            active_side: Side::Player,
            player_prestige,
            enemy_prestige,
            prestige_per_turn,
            visible_hexes: HashSet::new(),
            explored_hexes: HashSet::new(),
            fow_enabled: true,
            weather,
            next_weather,
            deployment_phase: false,
            deployment_hexes,
            outcome: ScenarioOutcome::Ongoing,
            log: vec![],
            last_move: None,
            pending_advance: None,
            pending_overrun: None,
            rng_state: init_rng,
        };

        state.push_log(format!(
            "Bitwa: {} ({}). Tura 1/{}.",
            state.scenario.name, state.scenario.date, state.max_turns
        ));
        state.recompute_visibility();
        state
    }

    /// Activates the pre-battle Deployment Phase so the player can rearrange units inside the deployment zone.
    pub fn enter_deployment_phase(&mut self) {
        if !self.deployment_hexes.is_empty() {
            self.deployment_phase = true;
            self.push_log(
                "Faza rozstawienia: przestaw swoje jednostki na polach rozstawienia i naciśnij [t], aby rozpocząć bitwę."
                    .to_string(),
            );
        }
    }

    /// Finishes the Deployment Phase and begins Turn 1.
    pub fn finish_deployment(&mut self) {
        if self.deployment_phase {
            self.deployment_phase = false;
            self.recompute_visibility();
            self.push_log(format!("Rozpoczęto bitwę! Tura 1/{}.", self.max_turns));
        }
    }

    /// Moves or swaps a player unit within `deployment_hexes` during the Deployment Phase.
    pub fn redeploy_unit(&mut self, unit_id: u32, dest: Hex) -> Result<(), String> {
        if !self.deployment_phase {
            return Err("Faza rozstawienia została już zakończona.".to_string());
        }
        if !self.deployment_hexes.contains(&dest) {
            return Err("To pole leży poza strefą rozstawienia.".to_string());
        }
        let (from_pos, u_class, u_name) = {
            let u = self.unit_by_id(unit_id).ok_or("Nie znaleziono jednostki.")?;
            if u.side != Side::Player {
                return Err("Można rozstawiać tylko własne jednostki.".to_string());
            }
            let ut = self.unit_type(&u.type_id);
            if ut.class == UnitClass::Fortification {
                return Err("Fortyfikacji nie można przestawiać.".to_string());
            }
            (u.pos, ut.class, u.name.clone())
        };
        if self.terrain_at(dest).move_cost(u_class).is_none() {
            return Err("Ten teren jest nieprzejezdny dla tej jednostki.".to_string());
        }

        if let Some(other) = self.unit_at(dest).cloned() {
            if other.side != Side::Player {
                return Err("Pole zajęte przez wroga.".to_string());
            }
            let other_class = self.unit_type(&other.type_id).class;
            if other_class == UnitClass::Fortification
                || self.terrain_at(from_pos).move_cost(other_class).is_none()
            {
                return Err("Nie można zamienić miejscami z tą jednostką.".to_string());
            }
            if let Some(u) = self.unit_by_id_mut(unit_id) {
                u.pos = dest;
            }
            if let Some(o) = self.unit_by_id_mut(other.id) {
                o.pos = from_pos;
            }
            self.push_log(format!("Zamieniono pozycje: {} ↔ {}.", u_name, other.name));
        } else if let Some(u) = self.unit_by_id_mut(unit_id) {
            u.pos = dest;
            self.push_log(format!("Rozstawiono {} na nowym polu.", u_name));
        }
        self.recompute_visibility();
        Ok(())
    }

    /// Returns supply level (100 = full, 50 = adjacent to 1 enemy, 0 = encircled by >=2 enemies).
    pub fn supply_level(&self, unit_id: u32) -> i32 {
        let Some(u) = self.unit_by_id(unit_id) else {
            return 0;
        };
        let adj_enemies = u
            .pos
            .neighbors()
            .iter()
            .filter(|&&nb| {
                self.unit_at(nb)
                    .map(|other| other.side != u.side)
                    .unwrap_or(false)
            })
            .count();
        match adj_enemies {
            0 => 100,
            1 => 50,
            _ => 0,
        }
    }

    /// Finds the best valid retreat hex for `defender_id` away from `attacker_pos`,
    /// or `None` if encircled with no escape route.
    /// Where a defender forced back by `attacker_pos` would retreat, and the movement points it
    /// takes (deducted from the unit's next turn). The unit moves away from the attacker, possibly
    /// several hexes, to the nearest hex out of enemy zones of control; if none is in reach, to the
    /// reachable hex farthest from the attacker (not next to it). `None` means it cannot retreat:
    /// it is surrounded, has no movement left for its next turn, or cannot move at all — then it
    /// surrenders. Fortifications never retreat (they hold or are destroyed).
    pub fn retreat_destination(&self, defender_id: u32, attacker_pos: Hex) -> Option<(Hex, i32)> {
        let def = self.unit_by_id(defender_id)?;
        let dt = self.unit_type(&def.type_id);
        if dt.class == UnitClass::Fortification || dt.is_air() {
            return None;
        }
        let hero = def.hero_movement_bonus();
        let (class, base, hard_tr) = match (def.embarked, self.unit_transport_type(def)) {
            (true, Some(tr)) => (UnitClass::Transport, tr.movement + hero, tr.is_hard_target),
            _ => (dt.class, if dt.movement > 0 { dt.movement + hero } else { 0 }, false),
        };
        let budget = base - def.retreat_spent;
        if budget <= 0 {
            return None;
        }
        // Path over the map as the unit would move, all enemies known (no fog for the engine).
        let mut probe = def.clone();
        probe.side = def.side;
        let reach = self.compute_reachable_unfogged(&probe, class, budget, hard_tr);
        let enemy_side = match def.side {
            Side::Player => Side::Enemy,
            Side::Enemy => Side::Player,
        };
        let in_enemy_zoc = |h: Hex| {
            h.neighbors()
                .iter()
                .any(|&n| self.unit_at_ground(n).map(|u| u.side == enemy_side).unwrap_or(false))
        };
        let mut options: Vec<(Hex, i32)> = reach
            .into_iter()
            .filter(|&(h, _)| h != def.pos && self.unit_at_ground(h).is_none())
            .filter(|&(h, _)| h.distance(attacker_pos) > def.pos.distance(attacker_pos))
            .collect();
        options.sort_by_key(|&(h, c)| (h.row, h.col, c));
        let safe = options
            .iter()
            .copied()
            .filter(|&(h, _)| !in_enemy_zoc(h))
            .min_by_key(|&(h, c)| (c, -h.distance(attacker_pos), -self.terrain_at(h).defense_bonus(), h.row, h.col));
        safe.or_else(|| {
            options
                .iter()
                .copied()
                .filter(|&(h, _)| h.distance(attacker_pos) >= 2)
                .min_by_key(|&(h, c)| (-h.distance(attacker_pos), c, -self.terrain_at(h).defense_bonus(), h.row, h.col))
        })
    }

    /// Hex a defender would retreat to (see [`retreat_destination`](Self::retreat_destination)).
    pub fn find_retreat_hex(&self, defender_id: u32, attacker_pos: Hex) -> Option<Hex> {
        self.retreat_destination(defender_id, attacker_pos).map(|(h, _)| h)
    }

    /// Resolves the next scenario index based on outcome and optional branching targets.
    pub fn next_scenario_index(&self) -> Option<usize> {
        let branch_id = match self.outcome {
            ScenarioOutcome::MajorVictory => self.scenario.next_on_major.as_deref(),
            ScenarioOutcome::MinorVictory => self.scenario.next_on_minor.as_deref(),
            _ => None,
        };
        if let Some(target_id) = branch_id {
            if let Some(idx) = self
                .campaign
                .scenarios
                .iter()
                .position(|s| s.id == target_id)
            {
                return Some(idx);
            }
        }
        let next = self.scenario_index + 1;
        if next < self.campaign.scenarios.len() {
            Some(next)
        } else {
            None
        }
    }

    pub fn push_log(&mut self, msg: String) {
        self.log.push(msg);
        if self.log.len() > 60 {
            self.log.remove(0);
        }
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    /// Returns a small random roll in [-1, 1] for combat variance.
    fn combat_jitter(&mut self) -> i32 {
        let r = (self.next_rand() % 100) as i32;
        if r < 22 {
            -1
        } else if r >= 78 {
            1
        } else {
            0
        }
    }

    pub fn in_bounds(&self, h: Hex) -> bool {
        h.col >= 0 && h.row >= 0 && (h.col as usize) < self.width && (h.row as usize) < self.height
    }

    pub fn terrain_at(&self, h: Hex) -> TerrainType {
        if self.in_bounds(h) {
            self.terrain[h.row as usize][h.col as usize]
        } else {
            TerrainType::Water
        }
    }

    pub fn unit_type(&self, type_id: &str) -> &UnitType {
        self.campaign
            .unit_types
            .get(type_id)
            .expect("unit type must exist in campaign units.toml")
    }

    pub fn unit_is_air(&self, unit: &Unit) -> bool {
        self.unit_type(&unit.type_id).is_air()
    }

    pub fn has_air_units(&self) -> bool {
        self.units
            .iter()
            .any(|u| u.strength > 0 && self.unit_is_air(u))
    }

    pub fn unit_at_ground(&self, h: Hex) -> Option<&Unit> {
        self.units
            .iter()
            .find(|u| u.pos == h && u.strength > 0 && !self.unit_is_air(u))
    }

    pub fn unit_at_air(&self, h: Hex) -> Option<&Unit> {
        self.units
            .iter()
            .find(|u| u.pos == h && u.strength > 0 && self.unit_is_air(u))
    }

    pub fn unit_at_exact_layer(&self, h: Hex, air: bool) -> Option<&Unit> {
        if air {
            self.unit_at_air(h)
        } else {
            self.unit_at_ground(h)
        }
    }

    pub fn unit_at_layer(&self, h: Hex, prefer_air: bool) -> Option<&Unit> {
        if prefer_air {
            self.unit_at_air(h).or_else(|| self.unit_at_ground(h))
        } else {
            self.unit_at_ground(h).or_else(|| self.unit_at_air(h))
        }
    }

    pub fn unit_at(&self, h: Hex) -> Option<&Unit> {
        self.unit_at_ground(h).or_else(|| self.unit_at_air(h))
    }

    /// True if `h` is a friendly-controlled Airfield (or uncontested neutral Airfield).
    pub fn is_friendly_airfield(&self, h: Hex, side: Side) -> bool {
        if self.terrain_at(h) != TerrainType::Airfield {
            return false;
        }
        if let Some(obj) = self.objectives.get(&h) {
            return obj.owner == Some(side);
        }
        !self.units.iter().any(|u| {
            u.side != side
                && u.strength > 0
                && !self.unit_is_air(u)
                && u.pos.distance(h) <= 1
        })
    }

    /// True if a living friendly aircraft carrier is on or adjacent to `h`.
    pub fn is_friendly_carrier_nearby(&self, h: Hex, side: Side) -> bool {
        self.units.iter().any(|u| {
            u.side == side
                && u.strength > 0
                && self.unit_type(&u.type_id).is_carrier
                && u.pos.distance(h) <= 1
        })
    }

    /// True if `unit` is currently at a valid air resupply point (friendly Airfield, or Carrier if `carrier_capable`).
    pub fn can_air_resupply(&self, unit: &Unit) -> bool {
        let ut = self.unit_type(&unit.type_id);
        if !ut.is_air() {
            return true;
        }
        if self.is_friendly_airfield(unit.pos, unit.side) {
            return true;
        }
        ut.carrier_capable && self.is_friendly_carrier_nearby(unit.pos, unit.side)
    }

    pub fn unit_by_id(&self, id: u32) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id && u.strength > 0)
    }

    pub fn unit_by_id_mut(&mut self, id: u32) -> Option<&mut Unit> {
        self.units.iter_mut().find(|u| u.id == id && u.strength > 0)
    }

    pub fn is_visible_to_player(&self, h: Hex) -> bool {
        !self.fow_enabled || self.visible_hexes.contains(&h)
    }

    pub fn is_explored_by_player(&self, h: Hex) -> bool {
        !self.fow_enabled || self.explored_hexes.contains(&h)
    }

    /// Recomputes Fog of War visibility for the Player side.
    pub fn recompute_visibility(&mut self) {
        self.visible_hexes.clear();

        // Friendly units spot hexes within spotting radius with LOS checks
        let player_units: Vec<(Hex, i32, bool)> = self
            .units
            .iter()
            .filter(|u| u.side == Side::Player && u.strength > 0)
            .map(|u| {
                let ut = self.unit_type(&u.type_id);
                let on_high = matches!(
                    self.terrain_at(u.pos),
                    TerrainType::Hill | TerrainType::Mountain
                );
                let spotting = (ut.spotting
                    + u.hero_spotting_bonus()
                    + if on_high { 1 } else { 0 }
                    - self.weather.spotting_penalty())
                .max(1);
                (u.pos, spotting, on_high)
            })
            .collect();

        for (pos, spotting, on_high) in player_units {
            for target in pos.hexes_in_range(spotting, |h| self.in_bounds(h)) {
                if self.has_los(pos, target, on_high) {
                    self.visible_hexes.insert(target);
                    self.explored_hexes.insert(target);
                }
            }
        }

        // Friendly objectives reveal adjacent hexes
        let obj_positions: Vec<Hex> = self
            .objectives
            .values()
            .filter(|o| o.owner == Some(Side::Player))
            .map(|o| o.pos)
            .collect();
        for pos in obj_positions {
            for h in pos.hexes_in_range(1, |h| self.in_bounds(h)) {
                self.visible_hexes.insert(h);
                self.explored_hexes.insert(h);
            }
        }
    }

    fn has_los(&self, from: Hex, to: Hex, viewer_on_high: bool) -> bool {
        let dist = from.distance(to);
        if dist <= 1 {
            return true;
        }
        let line = from.line_to(to);
        // Check intermediate hexes (exclude start and target)
        for &mid in &line[1..line.len() - 1] {
            let t = self.terrain_at(mid);
            if t.blocks_los() && !(viewer_on_high && t != TerrainType::Mountain) {
                return false;
            }
        }
        true
    }

    pub fn unit_transport_type(&self, unit: &Unit) -> Option<&UnitType> {
        unit.transport_id
            .as_deref()
            .and_then(|id| self.campaign.unit_types.get(id))
    }

    /// A land unit carried over water by sea transport (it stands on a water hex). It cannot
    /// attack, retaliate, dig in or take supplies, and defends at half strength.
    pub fn unit_at_sea(&self, unit: &Unit) -> bool {
        let ut = self.unit_type(&unit.type_id);
        !ut.is_air() && ut.class != UnitClass::Naval && self.terrain_at(unit.pos) == TerrainType::Water
    }

    /// A port for `side`: a land hex on the shore that is a town, city, fort or airfield, or an
    /// objective `side` holds. Land units embark onto sea transport only in a port.
    pub fn is_port(&self, h: Hex, side: Side) -> bool {
        let t = self.terrain_at(h);
        if !self.in_bounds(h) || t == TerrainType::Water {
            return false;
        }
        let shore = h.neighbors().iter().any(|&n| self.in_bounds(n) && self.terrain_at(n) == TerrainType::Water);
        let harbour = matches!(t, TerrainType::Town | TerrainType::City | TerrainType::Fort | TerrainType::Airfield)
            || self.objectives.get(&h).is_some_and(|o| o.owner == Some(side));
        shore && harbour
    }

    /// Where `side`'s land units may come ashore from the sea: a port or a beach (open, flat
    /// ground on the shore: plain or a road). Hills, woods, swamps and mountains on the coast are no landing places.
    pub fn is_landing_site(&self, h: Hex, side: Side) -> bool {
        if !self.in_bounds(h) {
            return false;
        }
        let shore = h.neighbors().iter().any(|&n| self.in_bounds(n) && self.terrain_at(n) == TerrainType::Water);
        self.is_port(h, side) || (shore && matches!(self.terrain_at(h), TerrainType::Clear | TerrainType::Road))
    }

    /// Whether `unit` may sail from where it stands this turn: a land unit that can move, has
    /// not moved, is not riding its own transport and stands in a port.
    pub fn can_embark_at_sea(&self, unit: &Unit) -> bool {
        let ut = self.unit_type(&unit.type_id);
        !ut.is_air()
            && !matches!(ut.class, UnitClass::Naval | UnitClass::Fortification)
            && ut.movement > 0
            && !unit.has_moved
            && !unit.embarked
            && self.is_port(unit.pos, unit.side)
    }

    /// Returns the unit type currently active on the map (transport type if embarked, base type otherwise).
    pub fn unit_effective_type<'a>(&'a self, unit: &Unit) -> &'a UnitType {
        if unit.embarked {
            if let Some(tr) = self.unit_transport_type(unit) {
                return tr;
            }
        }
        self.unit_type(&unit.type_id)
    }

    /// Maximum fuel capacity for this unit (taking organic transport into account).
    pub fn unit_max_fuel(&self, unit: &Unit) -> i32 {
        let base = self.unit_type(&unit.type_id).fuel;
        let tr = self.unit_transport_type(unit).map(|t| t.fuel).unwrap_or(0);
        base.max(tr)
    }

    /// Available organic transport types for `side` (filtered by scenario year).
    pub fn available_transports(&self, side: Side) -> Vec<&UnitType> {
        let faction_id = match side {
            Side::Player => &self.campaign.meta.player_faction.id,
            Side::Enemy => &self.campaign.meta.enemy_faction.id,
        };
        let year = self.scenario.year();
        self.campaign
            .unit_list
            .iter()
            .filter(|ut| {
                ut.is_transport()
                    && ut.cost > 0
                    && (ut.faction == *faction_id || ut.faction == "any")
                    && ut.is_available_in_year(year)
            })
            .collect()
    }

    pub fn to_saved_state(&self) -> SavedBattleState {
        let mut objectives: Vec<Objective> = self.objectives.values().cloned().collect();
        objectives.sort_by_key(|o| (o.pos.row, o.pos.col));
        let mut explored_hexes: Vec<Hex> = self.explored_hexes.iter().copied().collect();
        explored_hexes.sort_by_key(|h| (h.row, h.col));

        let mut deployment_hexes: Vec<Hex> = self.deployment_hexes.iter().copied().collect();
        deployment_hexes.sort_by_key(|h| (h.row, h.col));

        SavedBattleState {
            scenario_index: self.scenario_index,
            turn: self.turn,
            active_side: self.active_side,
            player_prestige: self.player_prestige,
            enemy_prestige: self.enemy_prestige,
            fow_enabled: self.fow_enabled,
            outcome: self.outcome,
            rng_state: self.rng_state,
            next_unit_id: self.next_unit_id,
            units: self.units.clone(),
            objectives,
            explored_hexes,
            log: self.log.clone(),
            weather: self.weather,
            next_weather: self.next_weather,
            deployment_phase: self.deployment_phase,
            deployment_hexes,
            preserved_core: self.preserved_core.clone(),
        }
    }

    pub fn from_saved_state(campaign: LoadedCampaign, saved: SavedBattleState) -> Self {
        let scenario = campaign.scenarios[saved.scenario_index].clone();
        let height = scenario.map.len();
        let width = scenario
            .map
            .iter()
            .map(|r| r.chars().count())
            .max()
            .unwrap_or(0);

        let mut terrain = vec![vec![TerrainType::Clear; width]; height];
        for (r, line) in scenario.map.iter().enumerate() {
            for (c, ch) in line.chars().enumerate() {
                if c < width {
                    terrain[r][c] = TerrainType::from_char(ch);
                }
            }
        }

        let objectives: HashMap<Hex, Objective> = saved
            .objectives
            .into_iter()
            .map(|o| (o.pos, o))
            .collect();
        let explored_hexes: HashSet<Hex> = saved.explored_hexes.into_iter().collect();
        let deployment_hexes: HashSet<Hex> = saved.deployment_hexes.into_iter().collect();

        let max_turns = scenario.max_turns;
        let major_victory_turns = scenario.major_victory_turns;
        let prestige_per_turn = scenario.prestige_per_turn;

        let mut state = Self {
            campaign,
            scenario_index: saved.scenario_index,
            scenario,
            width,
            height,
            terrain,
            objectives,
            units: saved.units,
            preserved_core: saved.preserved_core,
            next_unit_id: saved.next_unit_id,
            turn: saved.turn,
            max_turns,
            major_victory_turns,
            active_side: saved.active_side,
            player_prestige: saved.player_prestige,
            enemy_prestige: saved.enemy_prestige,
            prestige_per_turn,
            visible_hexes: HashSet::new(),
            explored_hexes,
            fow_enabled: saved.fow_enabled,
            weather: saved.weather,
            next_weather: saved.next_weather,
            deployment_phase: saved.deployment_phase,
            deployment_hexes,
            outcome: saved.outcome,
            log: saved.log,
            last_move: None,
            pending_advance: None,
            pending_overrun: None,
            rng_state: saved.rng_state,
        };
        state.recompute_visibility();
        state
    }

    /// The enemy's prestige per turn: half the scenario's income, spread over the battle's turn
    /// limit so that the enemy gets the same total whatever the difficulty (a longer battle does
    /// not buy it more units).
    pub fn enemy_income(&self) -> i32 {
        let half = self.prestige_per_turn / 2;
        let base = self.scenario.max_turns.max(1) as i64;
        let now = self.max_turns.max(1) as i64;
        (half as i64 * base / now) as i32
    }

    /// Sets the battle's turn limits for `difficulty` from its scenario's values.
    pub fn apply_difficulty(&mut self, difficulty: Difficulty) {
        self.max_turns = difficulty.turns(self.scenario.max_turns);
        self.major_victory_turns = difficulty.turns(self.scenario.major_victory_turns).min(self.max_turns);
    }

    pub fn victory_hex_counts(&self) -> (usize, usize) {
        let total = self.objectives.values().filter(|o| o.is_victory_hex).count();
        let owned = self
            .objectives
            .values()
            .filter(|o| o.is_victory_hex && o.owner == Some(Side::Player))
            .count();
        (owned, total)
    }

    pub fn check_outcome(&mut self) {
        if self.outcome != ScenarioOutcome::Ongoing {
            return;
        }
        let (owned, total) = self.victory_hex_counts();
        let player_alive = self.units.iter().any(|u| u.side == Side::Player && u.strength > 0);
        let enemy_alive = self.units.iter().any(|u| u.side == Side::Enemy && u.strength > 0);

        if !player_alive {
            self.outcome = ScenarioOutcome::Defeat;
            self.push_log("PORAŻKA! Wszystkie Twoje jednostki zostały zniszczone.".to_string());
            return;
        }

        if (total > 0 && owned == total) || !enemy_alive {
            if self.turn <= self.major_victory_turns {
                self.outcome = ScenarioOutcome::MajorVictory;
                self.push_log("WIELKIE ZWYCIĘSTWO! Wszystkie cele zdobyte przed czasem!".to_string());
            } else {
                self.outcome = ScenarioOutcome::MinorVictory;
                self.push_log("ZWYCIĘSTWO! Wszystkie cele strategiczne opanowane!".to_string());
            }
            return;
        }

        if self.turn > self.max_turns {
            self.outcome = ScenarioOutcome::Defeat;
            self.push_log("PORAŻKA! Przekroczono limit tur przed zdobyciem celów.".to_string());
        }
    }
}

