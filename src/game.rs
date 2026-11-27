use crate::data::{LoadedCampaign, ScenarioDef, TerrainType, UnitClass, UnitType, Weather};
use crate::hex::{reachable_hexes, Hex};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Player,
    Enemy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreUnit {
    pub type_id: String,
    pub name: String,
    pub strength: i32,
    pub experience: i32,
    #[serde(default)]
    pub transport_id: Option<String>,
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
}

impl Unit {
    pub fn stars(&self) -> i32 {
        (self.experience / 100).clamp(0, 5)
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedBattleState {
    pub scenario_index: usize,
    pub turn: u32,
    pub active_side: Side,
    pub player_prestige: i32,
    pub enemy_prestige: i32,
    pub fow_enabled: bool,
    pub outcome: ScenarioOutcome,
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
    rng_state: u64,
}

impl GameState {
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
                            .find(|o| o.owner == Some(Side::Player) && o.is_deploy_hex)
                            .map(|o| o.pos)
                    })
                    .unwrap_or(Hex::new(1, 1));

                for (i, cu) in core.iter().enumerate() {
                    let ut = campaign.unit_types.get(&cu.type_id);
                    let ammo = ut.map(|t| t.ammo).unwrap_or(6);
                    let mov = ut.map(|t| t.movement).unwrap_or(3);
                    let class = ut.map(|t| t.class).unwrap_or(UnitClass::Infantry);

                    let pos = if i < player_slots.len() && !occupied.contains(&player_slots[i]) {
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
                                    && terrain[h.row as usize][h.col as usize]
                                        .move_cost(class)
                                        .is_some()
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
                        movement_left: mov,
                        fuel,
                        transport_id: cu.transport_id.clone(),
                        embarked: false,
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
    pub fn find_retreat_hex(&self, defender_id: u32, attacker_pos: Hex) -> Option<Hex> {
        let def = self.unit_by_id(defender_id)?;
        let def_class = self.unit_type(&def.type_id).class;
        if def_class == UnitClass::Fortification {
            return None;
        }
        let enemy_side = match def.side {
            Side::Player => Side::Enemy,
            Side::Enemy => Side::Player,
        };
        let mut best: Option<(Hex, i32)> = None;
        for nb in def.pos.neighbors() {
            if !self.in_bounds(nb) || self.unit_at(nb).is_some() {
                continue;
            }
            if self.terrain_at(nb).move_cost(def_class).is_none() {
                continue;
            }
            let in_enemy_zoc = nb.neighbors().iter().any(|&nn| {
                self.unit_at(nn)
                    .map(|u| u.side == enemy_side)
                    .unwrap_or(false)
            });
            if in_enemy_zoc {
                continue;
            }
            // Prefer hexes farther from the attacker and with better cover
            let score = nb.distance(attacker_pos) * 10 + self.terrain_at(nb).defense_bonus();
            if best.map(|(_, s)| score > s).unwrap_or(true) {
                best = Some((nb, score));
            }
        }
        best.map(|(h, _)| h)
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

    /// Toggles embarked state (`[m]` Mount / Dismount) for a unit with an organic transport.
    /// Returns `Ok(true)` if now embarked, `Ok(false)` if now dismounted.
    pub fn toggle_embark(&mut self, unit_id: u32) -> Result<bool, String> {
        let (pos, side, currently_embarked, has_moved, has_attacked, name, tr_opt, can_capture) = {
            let u = self.unit_by_id(unit_id).ok_or("Brak jednostki.")?;
            let ut = self.unit_type(&u.type_id);
            let tr = self.unit_transport_type(u).cloned();
            (
                u.pos,
                u.side,
                u.embarked,
                u.has_moved,
                u.has_attacked,
                u.name.clone(),
                tr,
                ut.can_capture && !ut.is_air(),
            )
        };
        let Some(tr) = tr_opt else {
            return Err("Ta jednostka nie posiada transportu organicznego.".to_string());
        };

        if currently_embarked {
            // Dismounting is allowed even after moving so units aren't trapped in vulnerable trucks!
            if let Some(u) = self.unit_by_id_mut(unit_id) {
                u.embarked = false;
            }
            self.last_move = None;
            // Dismounting onto an enemy/neutral objective captures it immediately
            if can_capture {
                if let Some(obj) = self.objectives.get_mut(&pos) {
                    if obj.owner != Some(side) {
                        obj.owner = Some(side);
                        let obj_name = obj.name.clone();
                        let bonus = obj.prestige_bonus;
                        let award = match side {
                            Side::Player if !obj.captured_by_player => {
                                obj.captured_by_player = true;
                                true
                            }
                            Side::Enemy if !obj.captured_by_enemy => {
                                obj.captured_by_enemy = true;
                                true
                            }
                            _ => false,
                        };
                        if award {
                            match side {
                                Side::Player => self.player_prestige += bonus,
                                Side::Enemy => self.enemy_prestige += bonus,
                            }
                            self.push_log(format!(
                                "{} wyładowuje się i zdobywa {} (+{} prestiżu)!",
                                name, obj_name, bonus
                            ));
                        } else {
                            self.push_log(format!("{} wyładowuje się i odbija {}!", name, obj_name));
                        }
                        self.check_outcome();
                        return Ok(false);
                    }
                }
            }
            self.push_log(format!("{} wyładowuje się z transportu.", name));
            Ok(false)
        } else {
            if has_moved || has_attacked {
                return Err("Nie można załadować jednostki do transportu po wykonaniu akcji.".to_string());
            }
            if self.terrain_at(pos).move_cost(UnitClass::Transport).is_none() {
                return Err("Transport nie może operować w tym terenie.".to_string());
            }
            if let Some(u) = self.unit_by_id_mut(unit_id) {
                u.embarked = true;
                u.entrenchment = 0;
            }
            self.last_move = None;
            self.push_log(format!("{} ładuje się do transportu ({}).", name, tr.name));
            Ok(true)
        }
    }

    /// Computes reachable hexes for a unit using a specific movement profile (`class`, `budget`, `is_air`, `is_armored_tr`).
    fn compute_reachable_with_profile(
        &self,
        unit: &Unit,
        class: UnitClass,
        budget: i32,
        is_air: bool,
        is_armored_tr: bool,
    ) -> HashMap<Hex, i32> {
        if budget <= 0 {
            return HashMap::new();
        }
        let side = unit.side;
        let respect_fow = side == Side::Player && self.fow_enabled;
        let weather = self.weather;

        let enemy_positions: HashSet<Hex> = self
            .units
            .iter()
            .filter(|u| u.side != side && u.strength > 0 && self.unit_is_air(u) == is_air)
            .filter(|u| !respect_fow || self.visible_hexes.contains(&u.pos))
            .map(|u| u.pos)
            .collect();

        let friendly_positions: HashSet<Hex> = self
            .units
            .iter()
            .filter(|u| {
                u.side == side
                    && u.strength > 0
                    && u.id != unit.id
                    && self.unit_is_air(u) == is_air
            })
            .map(|u| u.pos)
            .collect();

        reachable_hexes(
            unit.pos,
            budget,
            |h| self.in_bounds(h),
            |h| {
                if enemy_positions.contains(&h) {
                    return None;
                }
                if is_air {
                    return Some(1);
                }
                let t = self.terrain_at(h);
                t.move_cost(class).map(|c| {
                    // Armored halftracks handle forests & swamps 1 point better than wheeled trucks
                    let base = if class == UnitClass::Transport
                        && is_armored_tr
                        && matches!(t, TerrainType::Forest | TerrainType::Swamp)
                    {
                        (c - 1).max(1)
                    } else {
                        c
                    };
                    base + weather.extra_move_cost(t, class)
                })
            },
            |h| {
                if is_air {
                    h.neighbors().iter().any(|n| enemy_positions.contains(n))
                } else {
                    (class != UnitClass::Naval && self.terrain_at(h) == TerrainType::River)
                        || h.neighbors().iter().any(|n| enemy_positions.contains(n))
                }
            },
            |h| !friendly_positions.contains(&h),
        )
    }

    /// Variant A (Panzer General) split reachability:
    /// returns `(normal_reachable, transport_only_reachable)`.
    /// Clicking a hex in `transport_only_reachable` automatically embarks the unit into its organic transport!
    pub fn reachable_split_for_unit(&self, unit_id: u32) -> (HashMap<Hex, i32>, HashMap<Hex, i32>) {
        let Some(unit) = self.unit_by_id(unit_id) else {
            return (HashMap::new(), HashMap::new());
        };
        if unit.has_moved || unit.strength <= 0 {
            return (HashMap::new(), HashMap::new());
        }
        let ut = self.unit_type(&unit.type_id);
        let is_air = ut.is_air();

        if unit.embarked {
            if let Some(tr) = self.unit_transport_type(unit) {
                let mut budget = tr.movement;
                if tr.fuel > 0 {
                    budget = budget.min(unit.fuel);
                }
                let normal = self.compute_reachable_with_profile(
                    unit,
                    UnitClass::Transport,
                    budget,
                    false,
                    tr.is_hard_target,
                );
                return (normal, HashMap::new());
            }
        }

        let mut budget = if ut.has_recon_move() && unit.movement_left > 0 {
            unit.movement_left
        } else {
            ut.movement
        };
        if is_air && matches!(self.weather, Weather::Rain | Weather::Snow) {
            budget = (budget - 2).max(1);
        }
        if ut.fuel > 0 {
            budget = budget.min(unit.fuel);
        }
        let normal = self.compute_reachable_with_profile(unit, ut.class, budget, is_air, false);

        // If dismounted and owns an organic transport, compute extended transport-only reachability
        let mut transport_only = HashMap::new();
        if !is_air && !unit.embarked && self.terrain_at(unit.pos).move_cost(UnitClass::Transport).is_some() {
            if let Some(tr) = self.unit_transport_type(unit) {
                let mut tr_budget = tr.movement;
                if tr.fuel > 0 {
                    tr_budget = tr_budget.min(unit.fuel);
                }
                let tr_map = self.compute_reachable_with_profile(
                    unit,
                    UnitClass::Transport,
                    tr_budget,
                    false,
                    tr.is_hard_target,
                );
                for (h, cost) in tr_map {
                    if !normal.contains_key(&h) {
                        transport_only.insert(h, cost);
                    }
                }
            }
        }
        (normal, transport_only)
    }

    /// Computes reachable hexes for a unit (respecting terrain, ZoC, fuel, organic transport, and blocking enemies).
    /// Note: For Player with FoW enabled, hidden enemies do not block pathfinding preview,
    /// and attempting to move into a hidden enemy triggers an ambush!
    pub fn reachable_for_unit(&self, unit_id: u32) -> HashMap<Hex, i32> {
        let (mut normal, tr_only) = self.reachable_split_for_unit(unit_id);
        for (h, c) in tr_only {
            normal.entry(h).or_insert(c);
        }
        normal
    }

    /// Returns enemy unit IDs attackable by `unit_id` from its current position.
    pub fn attackable_targets(&self, unit_id: u32) -> Vec<u32> {
        let Some(unit) = self.unit_by_id(unit_id) else {
            return Vec::new();
        };
        if unit.has_attacked || unit.ammo <= 0 || unit.strength <= 0 || unit.embarked {
            return Vec::new();
        }
        let ut = self.unit_type(&unit.type_id);
        let att_air = ut.is_air();
        let respect_fow = unit.side == Side::Player && self.fow_enabled;

        self.units
            .iter()
            .filter(|t| t.side != unit.side && t.strength > 0)
            .filter(|t| !respect_fow || self.visible_hexes.contains(&t.pos))
            .filter(|t| {
                let dt = self.unit_type(&t.type_id);
                let def_air = dt.is_air();
                let d = unit.pos.distance(t.pos);
                if def_air {
                    if !ut.can_actively_attack_air() {
                        return false;
                    }
                    if att_air {
                        d >= 1 && d <= ut.range.max(1)
                    } else {
                        // Ground AntiAir / Naval can engage air directly overhead (d==0) or in range
                        d <= ut.range.max(1)
                    }
                } else if att_air {
                    // Air units attack ground targets directly underneath (d==0) or adjacent (d<=range)
                    d <= ut.range.max(1)
                } else {
                    d >= 1 && d <= ut.range
                }
            })
            .map(|t| t.id)
            .collect()
    }

    /// Returns true if the unit still has at least one meaningful action this turn
    /// (hasn't moved yet, OR has moved but still has an attackable enemy in range).
    pub fn unit_can_act(&self, unit: &Unit) -> bool {
        if unit.strength <= 0 {
            return false;
        }
        if !unit.has_moved {
            return true;
        }
        !unit.has_attacked && !self.attackable_targets(unit.id).is_empty()
    }

    /// Returns (ready_units, total_units) for the player side.
    pub fn player_action_counts(&self) -> (usize, usize) {
        let mut ready = 0;
        let mut total = 0;
        for u in &self.units {
            if u.side == Side::Player && u.strength > 0 {
                total += 1;
                if self.unit_can_act(u) {
                    ready += 1;
                }
            }
        }
        (ready, total)
    }

    /// Returns the number of surviving player CORE units on the battlefield.
    pub fn player_core_count(&self) -> usize {
        self.units
            .iter()
            .filter(|u| u.side == Side::Player && u.is_core && u.strength > 0)
            .count()
    }

    /// Moves a unit to `dest` (must be reachable). Handles auto-embark (Variant A), fuel, ambushes & objective capture.
    pub fn move_unit(&mut self, unit_id: u32, dest: Hex) -> Result<(), String> {
        let (normal_map, tr_only_map) = self.reachable_split_for_unit(unit_id);
        let (move_cost, auto_embark) = if let Some(&c) = normal_map.get(&dest) {
            (c, false)
        } else if let Some(&c) = tr_only_map.get(&dest) {
            (c, true)
        } else {
            return Err("Cel poza zasięgiem ruchu.".to_string());
        };

        let is_air = self
            .unit_by_id(unit_id)
            .map(|u| self.unit_is_air(u))
            .unwrap_or(false);

        // Check for ambush (hidden enemy on destination in the same layer) — CANNOT be undone!
        if let Some(enemy) = self.unit_at_exact_layer(dest, is_air).cloned() {
            if let Some(unit) = self.unit_by_id(unit_id).cloned() {
                if enemy.side != unit.side {
                    self.last_move = None;
                    // Find an adjacent empty hex along the line from unit.pos to dest
                    let line = unit.pos.line_to(dest);
                    let stop_hex = line
                        .iter()
                        .rev()
                        .skip(1)
                        .find(|&&h| h == unit.pos || self.unit_at_exact_layer(h, is_air).is_none())
                        .copied()
                        .unwrap_or(unit.pos);

                    if let Some(u) = self.unit_by_id_mut(unit_id) {
                        u.pos = stop_hex;
                        u.has_moved = true;
                        u.entrenchment = 0;
                        if auto_embark {
                            u.embarked = true;
                        }
                    }
                    self.push_log(format!("ZASADZKA! {} wpada na {}!", unit.name, enemy.name));
                    self.recompute_visibility();
                    let _ = self.resolve_combat(enemy.id, unit_id, true);
                    self.recompute_visibility();
                    self.check_outcome();
                    return Ok(());
                }
            }
        }

        let (
            side,
            can_capture,
            unit_name,
            from_pos,
            prev_entrenchment,
            prev_mov_left,
            prev_has_moved,
            prev_has_attacked,
            has_recon,
            max_mov,
            prev_fuel,
            prev_embarked,
            moving_embarked,
            uses_fuel,
            is_towed,
        ) = {
            let u = self.unit_by_id(unit_id).ok_or("Nie znaleziono jednostki")?;
            let ut = self.unit_type(&u.type_id);
            let tr = self.unit_transport_type(u);
            let cur_left = if u.movement_left > 0 { u.movement_left } else { ut.movement };
            let moving_embarked = u.embarked || auto_embark;
            let uses_fuel = if moving_embarked {
                tr.map(|t| t.fuel > 0).unwrap_or(false)
            } else {
                ut.fuel > 0
            };
            (
                u.side,
                ut.can_capture && !ut.is_air() && !moving_embarked,
                u.name.clone(),
                u.pos,
                u.entrenchment,
                cur_left,
                u.has_moved,
                u.has_attacked,
                ut.has_recon_move() && !moving_embarked,
                ut.movement,
                u.fuel,
                u.embarked,
                moving_embarked,
                uses_fuel,
                ut.is_towed_gun(),
            )
        };
        let prev_objective = self.objectives.get(&dest).cloned();
        let prev_player_prestige = self.player_prestige;

        // Recon Move (Skirmishers & light recon cavalry): can move in multiple hops per turn until movement_left == 0 or entering ZoC/River
        let entered_zoc = dest.neighbors().iter().any(|&nb| {
            self.unit_at_exact_layer(nb, is_air)
                .map(|other| other.side != side)
                .unwrap_or(false)
        });
        let entered_river = !is_air && self.terrain_at(dest) == TerrainType::River;
        let new_mov_left = (prev_mov_left - move_cost).max(0);
        let can_continue_recon = has_recon
            && max_mov > 0
            && new_mov_left > 0
            && !entered_zoc
            && !entered_river;

        if let Some(u) = self.unit_by_id_mut(unit_id) {
            u.pos = dest;
            u.entrenchment = 0;
            u.embarked = moving_embarked;
            if uses_fuel {
                u.fuel = (u.fuel - move_cost).max(0);
            }
            if moving_embarked && is_towed {
                // Towed Artillery / AntiAir cannot fire in the same turn after moving on transport
                u.has_attacked = true;
            }
            if can_continue_recon {
                u.movement_left = new_mov_left;
                u.has_moved = false;
            } else {
                u.movement_left = 0;
                u.has_moved = true;
            }
        }

        // Capture objective if applicable
        if can_capture {
            if let Some(obj) = self.objectives.get_mut(&dest) {
                if obj.owner != Some(side) {
                    obj.owner = Some(side);
                    let obj_name = obj.name.clone();
                    let bonus = obj.prestige_bonus;
                    let award = match side {
                        Side::Player if !obj.captured_by_player => {
                            obj.captured_by_player = true;
                            true
                        }
                        Side::Enemy if !obj.captured_by_enemy => {
                            obj.captured_by_enemy = true;
                            true
                        }
                        _ => false,
                    };
                    if award {
                        match side {
                            Side::Player => self.player_prestige += bonus,
                            Side::Enemy => self.enemy_prestige += bonus,
                        }
                        self.push_log(format!(
                            "{} zdobywa {} (+{} prestiżu)!",
                            unit_name, obj_name, bonus
                        ));
                    } else {
                        self.push_log(format!("{} odbija {}!", unit_name, obj_name));
                    }
                }
            }
        }

        self.recompute_visibility();
        self.check_outcome();

        if side == Side::Player && self.outcome == ScenarioOutcome::Ongoing {
            self.last_move = Some(UndoMove {
                unit_id,
                from: from_pos,
                to: dest,
                prev_entrenchment,
                prev_movement_left: prev_mov_left,
                prev_has_moved,
                prev_objective,
                prev_player_prestige,
                prev_fuel,
                prev_embarked,
                prev_has_attacked,
            });
        } else {
            self.last_move = None;
        }
        Ok(())
    }

    /// Undoes the player's last non-ambush movement (before any attack or other action).
    pub fn undo_last_move(&mut self) -> Result<(u32, Hex), String> {
        let Some(undo) = self.last_move.take() else {
            return Err("Brak ruchu do cofnięcia.".to_string());
        };
        if self.outcome != ScenarioOutcome::Ongoing || self.active_side != Side::Player {
            return Err("Nie można teraz cofnąć ruchu.".to_string());
        }
        let is_air = self
            .unit_by_id(undo.unit_id)
            .map(|u| self.unit_is_air(u))
            .unwrap_or(false);
        if self.unit_at_exact_layer(undo.from, is_air).is_some() {
            return Err("Poprzednie pole jest już zajęte.".to_string());
        }
        let unit_name = {
            let u = self
                .unit_by_id(undo.unit_id)
                .ok_or("Jednostka nie istnieje.")?;
            if u.pos != undo.to || (u.has_attacked && !undo.prev_has_attacked && !(u.embarked && self.unit_type(&u.type_id).is_towed_gun())) {
                return Err("Nie można cofnąć ruchu po wykonaniu ataku.".to_string());
            }
            u.name.clone()
        };

        if let Some(u) = self.unit_by_id_mut(undo.unit_id) {
            u.pos = undo.from;
            u.has_moved = undo.prev_has_moved;
            u.has_attacked = undo.prev_has_attacked;
            u.movement_left = undo.prev_movement_left;
            u.entrenchment = undo.prev_entrenchment;
            u.fuel = undo.prev_fuel;
            u.embarked = undo.prev_embarked;
        }
        if let Some(prev_obj) = undo.prev_objective {
            self.objectives.insert(undo.to, prev_obj);
        }
        self.player_prestige = undo.prev_player_prestige;
        self.recompute_visibility();
        self.push_log(format!("Cofnięto ruch: {}.", unit_name));
        Ok((undo.unit_id, undo.from))
    }

    /// Finds the strongest friendly support unit adjacent to `defender` with ammo > 0:
    /// - Against ground close assaults (dist == 1): strongest ranged unit (`range >= 2`, non-air).
    /// - Against air attacks: strongest nearby AntiAir (in AA range) or adjacent friendly AirFighter escort.
    fn find_supporting_artillery(&self, attacker_id: u32, defender_id: u32) -> Option<u32> {
        let att = self.unit_by_id(attacker_id)?;
        let def = self.unit_by_id(defender_id)?;
        let att_t = self.unit_type(&att.type_id);

        if att_t.is_air() {
            return self
                .units
                .iter()
                .filter(|u| {
                    if u.side != def.side || u.id == def.id || u.strength <= 0 || u.ammo <= 0 || u.embarked {
                        return false;
                    }
                    let ut = self.unit_type(&u.type_id);
                    if ut.air_attack <= 0 {
                        return false;
                    }
                    let d = u.pos.distance(def.pos);
                    match ut.class {
                        UnitClass::AntiAir => d <= ut.range.max(1),
                        UnitClass::AirFighter => d <= 1,
                        _ => false,
                    }
                })
                .max_by_key(|u| {
                    let ut = self.unit_type(&u.type_id);
                    u.strength * (ut.air_attack + u.stars())
                })
                .map(|u| u.id);
        }

        if att.pos.distance(def.pos) != 1 {
            return None;
        }

        self.units
            .iter()
            .filter(|u| {
                let ut = self.unit_type(&u.type_id);
                u.side == def.side
                    && u.id != def.id
                    && u.strength > 0
                    && u.ammo > 0
                    && !u.embarked
                    && !ut.is_air()
                    && ut.range >= 2
                    && u.pos.distance(def.pos) == 1
            })
            .max_by_key(|u| {
                let ut = self.unit_type(&u.type_id);
                let atk = if att_t.is_hard_target {
                    ut.hard_attack
                } else {
                    ut.soft_attack
                } + u.stars();
                u.strength * atk
            })
            .map(|u| u.id)
    }

    /// Returns the highest command/support aura bonus provided by an adjacent living friendly unit.
    pub fn aura_bonus_for(&self, unit_id: u32) -> i32 {
        let Some(u) = self.unit_by_id(unit_id) else {
            return 0;
        };
        let mut best = 0;
        for ally in &self.units {
            if ally.id != u.id
                && ally.side == u.side
                && ally.strength > 0
                && ally.pos.distance(u.pos) == 1
            {
                let bonus = self.unit_type(&ally.type_id).aura_bonus;
                if bonus > best {
                    best = bonus;
                }
            }
        }
        best
    }

    pub fn preview_combat(&self, attacker_id: u32, defender_id: u32) -> Option<CombatPreview> {
        let att = self.unit_by_id(attacker_id)?;
        let def = self.unit_by_id(defender_id)?;
        if att.embarked {
            return None;
        }
        let att_t = self.unit_type(&att.type_id);
        // Embarked defenders fight using their transport's defense, hard/soft target class, and retaliation!
        let def_t = self.unit_effective_type(def);
        let def_entrenchment = if def.embarked { 0 } else { def.entrenchment };

        let att_air = att_t.is_air();
        let def_air = def_t.is_air();
        let dist = att.pos.distance(def.pos);
        if att.ammo <= 0 {
            return None;
        }
        if def_air {
            if !att_t.can_actively_attack_air() {
                return None;
            }
            if att_air {
                if dist < 1 || dist > att_t.range.max(1) {
                    return None;
                }
            } else if dist > att_t.range.max(1) {
                return None;
            }
        } else if att_air {
            if dist > att_t.range.max(1) {
                return None;
            }
        } else if dist < 1 || dist > att_t.range {
            return None;
        }

        let def_terrain = self.terrain_at(def.pos);
        let att_terrain = self.terrain_at(att.pos);
        let attacker_aura = self.aura_bonus_for(attacker_id);
        let defender_aura = self.aura_bonus_for(defender_id);

        // Defensive support fire (artillery/ranged vs ground, AntiAir/Fighter escort vs air) fires FIRST
        let support_artillery_id = self.find_supporting_artillery(attacker_id, defender_id);
        let expected_support_loss = if let Some(art_id) = support_artillery_id {
            if let Some(art) = self.unit_by_id(art_id) {
                let art_t = self.unit_type(&art.type_id);
                let art_power = if att_air {
                    art_t.air_attack
                } else if att_t.is_hard_target {
                    art_t.hard_attack
                } else {
                    art_t.soft_attack
                } + art.stars()
                    + self.aura_bonus_for(art_id);
                let att_defense = if att_air {
                    att_t.effective_air_defense() + att.stars() + attacker_aura
                } else {
                    let att_base = if att_terrain.is_close_terrain() {
                        att_t.close_defense
                    } else {
                        att_t.defense
                    };
                    att_base + att_terrain.defense_bonus() + att.entrenchment + att.stars() + attacker_aura
                };
                let art_eff_str = (art.strength - art.suppressed).max(1);
                calc_expected_damage(art_eff_str, art_power, att_defense).min(att.strength)
            } else {
                0
            }
        } else {
            0
        };

        let retaliates = def.ammo > 0
            && def.strength > 0
            && if att_air {
                def_t.air_attack > 0 && dist <= def_t.range.max(1)
            } else if def_air {
                dist <= def_t.range.max(1) && (def_t.soft_attack > 0 || def_t.hard_attack > 0)
            } else if def.embarked {
                dist <= def_t.range.max(1) && (def_t.soft_attack > 0 || def_t.hard_attack > 0)
            } else {
                dist <= def_t.range
            };

        let air_weather_penalty = if att_air && matches!(self.weather, Weather::Rain | Weather::Snow) {
            2
        } else {
            0
        };
        let att_power = (if def_air {
            att_t.air_attack
        } else if def_t.is_hard_target {
            att_t.hard_attack
        } else {
            att_t.soft_attack
        } + att.stars()
            + attacker_aura
            - self.weather.attack_penalty()
            - air_weather_penalty)
        .max(1);

        let terrain_bonus = if def_air { 0 } else { def_terrain.defense_bonus() };
        let def_defense = if def_air {
            def_t.effective_air_defense() + def.stars() + defender_aura
        } else if att_air {
            def_t.effective_air_defense() + def_entrenchment + def.stars() + defender_aura
        } else {
            let def_base = if def_terrain.is_close_terrain() {
                def_t.close_defense
            } else {
                def_t.defense
            };
            def_base + terrain_bonus + def_entrenchment + def.stars() + defender_aura
        };

        // Attacker strength after surviving defensive support fire
        let att_after_support = (att.strength - expected_support_loss).max(0);
        let att_eff_str = (att_after_support - att.suppressed).max(0);
        let exp_def_loss = if att_eff_str > 0 {
            calc_expected_damage(att_eff_str, att_power, def_defense)
        } else {
            0
        };

        // Retaliation damage (accounting for initiative)
        let exp_retal_loss = if retaliates && att_after_support > 0 {
            let att_init = att_t.initiative + att.stars();
            let def_init = def_t.initiative + def.stars() + if !def_air && def.entrenchment > 0 { 1 } else { 0 };

            let def_firing_str = if att_init > def_init {
                (def.strength - exp_def_loss - def.suppressed).max(0)
            } else {
                (def.strength - def.suppressed).max(1)
            };

            if def_firing_str == 0 {
                0
            } else {
                let def_power = if att_air {
                    def_t.air_attack
                } else if att_t.is_hard_target {
                    def_t.hard_attack
                } else {
                    def_t.soft_attack
                } + def.stars()
                    + defender_aura;
                let att_defense = if att_air {
                    att_t.effective_air_defense() + att.stars() + attacker_aura
                } else if def_air {
                    att_t.effective_air_defense() + att.entrenchment + att.stars() + attacker_aura
                } else {
                    let att_base = if att_terrain.is_close_terrain() {
                        att_t.close_defense
                    } else {
                        att_t.defense
                    };
                    att_base + att_terrain.defense_bonus() + att.entrenchment + att.stars() + attacker_aura
                };
                calc_expected_damage(def_firing_str, def_power, att_defense)
            }
        } else {
            0
        };

        let defender_trapped = !att_air
            && !def_air
            && dist == 1
            && def_t.class != UnitClass::Fortification
            && self.find_retreat_hex(defender_id, att.pos).is_none();

        Some(CombatPreview {
            attacker_id,
            defender_id,
            expected_attacker_loss: (expected_support_loss + exp_retal_loss).min(att.strength),
            expected_defender_loss: exp_def_loss.min(def.strength),
            expected_support_loss,
            support_artillery_id,
            retaliates,
            terrain_bonus,
            entrenchment: def.entrenchment,
            defender_trapped,
            attacker_aura,
            defender_aura,
        })
    }

    pub fn resolve_combat(
        &mut self,
        attacker_id: u32,
        defender_id: u32,
        is_ambush: bool,
    ) -> Result<(i32, i32), String> {
        if !is_ambush {
            let att = self.unit_by_id(attacker_id).ok_or("Brak atakującego.")?;
            if att.has_attacked {
                return Err("Ta jednostka już atakowała w tej turze.".to_string());
            }
        }
        let preview = self
            .preview_combat(attacker_id, defender_id)
            .ok_or("Nie można zaatakować tego celu.")?;

        let (att_class, att_side, att_pos) = {
            let a = self.unit_by_id(attacker_id).ok_or("Brak atakującego")?;
            (self.unit_type(&a.type_id).class, a.side, a.pos)
        };
        let (att_name, def_name, att_str, def_str, def_pos, def_class, def_cost) = {
            let a = self.unit_by_id(attacker_id).unwrap();
            let d = self.unit_by_id(defender_id).unwrap();
            let dt = self.unit_type(&d.type_id);
            (a.name.clone(), d.name.clone(), a.strength, d.strength, d.pos, dt.class, dt.cost)
        };

        // 1. Resolve defensive artillery support fire FIRST (if applicable and not an ambush)
        let mut support_loss = 0;
        if !is_ambush {
            if let Some(art_id) = preview.support_artillery_id {
                let jitter_sup = self.combat_jitter();
                support_loss = (preview.expected_support_loss + jitter_sup).clamp(0, att_str);
                let art_name = self
                    .unit_by_id(art_id)
                    .map(|u| u.name.clone())
                    .unwrap_or_else(|| "Artyleria".to_string());
                if let Some(art) = self.unit_by_id_mut(art_id) {
                    art.ammo = (art.ammo - 1).max(0);
                    art.experience = (art.experience + support_loss * 10).min(500);
                }
                self.push_log(format!(
                    "✹ Wsparcie: {} ostrzeliwuje {} (-{})!",
                    art_name, att_name, support_loss
                ));
            }
        }

        let remaining_att_str = (att_str - support_loss).max(0);
        let jitter_def = self.combat_jitter();
        let jitter_att = self.combat_jitter();

        let def_loss = if remaining_att_str > 0 {
            (preview.expected_defender_loss + jitter_def).clamp(0, def_str)
        } else {
            0
        };
        let retal_expected = (preview.expected_attacker_loss - preview.expected_support_loss).max(0);
        let retal_loss = if preview.retaliates
            && !is_ambush
            && remaining_att_str > 0
            && (def_str - def_loss) > 0
        {
            (retal_expected + jitter_att).clamp(0, remaining_att_str)
        } else {
            0
        };
        let att_loss = (support_loss + retal_loss).min(att_str);

        // Apply attacker state
        if let Some(a) = self.unit_by_id_mut(attacker_id) {
            a.strength = (a.strength - att_loss).max(0);
            a.ammo = (a.ammo - 1).max(0);
            if !is_ambush {
                a.has_attacked = true;
                a.has_moved = true;
            }
            a.experience = (a.experience + def_loss * 12).min(500);
        }

        // Apply defender state
        if let Some(d) = self.unit_by_id_mut(defender_id) {
            d.strength = (d.strength - def_loss).max(0);
            if preview.retaliates && !is_ambush {
                d.ammo = (d.ammo - 1).max(0);
                d.experience = (d.experience + att_loss * 12).min(500);
            }
            if matches!(att_class, UnitClass::Artillery | UnitClass::Naval | UnitClass::AirBomber) {
                d.entrenchment = (d.entrenchment - 1).max(0);
                d.suppressed = (d.suppressed + 2).min(4);
            } else if def_loss > 0 {
                d.entrenchment = (d.entrenchment - 1).max(0);
            }
        }

        // Retreat & Surrender in encirclement (classic Panzer General rule on close assault)
        let mut retreat_note: Option<String> = None;
        let def_remaining = self.unit_by_id(defender_id).map(|u| u.strength).unwrap_or(0);
        let att_remaining = self.unit_by_id(attacker_id).map(|u| u.strength).unwrap_or(0);
        let is_close_assault = att_pos.distance(def_pos) == 1;
        let force_retreat = !is_ambush
            && is_close_assault
            && def_remaining > 0
            && def_class != UnitClass::Fortification
            && ((def_loss >= 3 && def_loss > att_loss)
                || (def_remaining <= 3 && def_loss >= 2 && att_remaining > def_remaining));

        if force_retreat {
            if let Some(retreat_hex) = self.find_retreat_hex(defender_id, att_pos) {
                if let Some(d) = self.unit_by_id_mut(defender_id) {
                    d.pos = retreat_hex;
                    d.entrenchment = 0;
                    d.suppressed = (d.suppressed + 1).min(4);
                }
                retreat_note = Some(format!("↩ {} wycofuje się!", def_name));
            } else {
                // Encircled with no escape route -> Surrender + prestige bonus!
                if let Some(d) = self.unit_by_id_mut(defender_id) {
                    d.strength = 0;
                }
                let bonus = (def_cost / 4).max(25);
                match att_side {
                    Side::Player => self.player_prestige += bonus,
                    Side::Enemy => self.enemy_prestige += bonus,
                }
                retreat_note = Some(format!(
                    "🏳 {} okrążona bez drogi odwrotu — PODDAJE SIĘ! (+{} prestiżu)",
                    def_name, bonus
                ));
            }
        }

        // Remove destroyed/surrendered units
        let def_destroyed = self.unit_by_id(defender_id).is_none();
        let att_destroyed = self.unit_by_id(attacker_id).is_none();
        self.units.retain(|u| u.strength > 0);

        let mut msg = format!(
            "{} -> {}: straty -{} / -{}",
            att_name, def_name, att_loss, def_loss
        );
        if def_destroyed && retreat_note.is_none() {
            msg.push_str(&format!(" [{} zniszczona!]", def_name));
        }
        if att_destroyed {
            msg.push_str(&format!(" [{} zniszczona!]", att_name));
        }
        self.push_log(msg);
        if let Some(note) = retreat_note {
            self.push_log(note);
        }
        self.last_move = None;

        self.recompute_visibility();
        self.check_outcome();
        Ok((att_loss, def_loss))
    }

    pub fn reinforce_cost(&self, unit_id: u32, elite: bool) -> Option<i32> {
        let u = self.unit_by_id(unit_id)?;
        let missing = 10 - u.strength;
        if missing <= 0 {
            return None;
        }
        let supply = self.supply_level(unit_id);
        if supply == 0 {
            return None;
        }
        let gain = if supply < 100 {
            (missing + 1) / 2
        } else {
            missing
        };
        let ut = self.unit_type(&u.type_id);
        let base = ((ut.cost * gain) as f64 / 10.0).ceil() as i32;
        let cost = if elite { (base * 3) / 2 } else { base };
        Some(cost.max(10))
    }

    pub fn reinforce_unit(&mut self, unit_id: u32, elite: bool) -> Result<(), String> {
        let (side, has_acted, max_ammo, max_fuel, cur_str, name) = {
            let u = self.unit_by_id(unit_id).ok_or("Brak jednostki")?;
            let ut = self.unit_type(&u.type_id);
            (
                u.side,
                u.has_moved || u.has_attacked,
                ut.ammo,
                self.unit_max_fuel(u),
                u.strength,
                u.name.clone(),
            )
        };
        if has_acted {
            return Err("Jednostka już działała w tej turze.".to_string());
        }
        let supply = self.supply_level(unit_id);
        if supply == 0 {
            return Err("Brak zaopatrzenia — jednostka jest okrążona przez wroga!".to_string());
        }
        let missing = 10 - cur_str;
        if missing <= 0 {
            return Err("Jednostka ma już pełny stan (10/10).".to_string());
        }
        let cost = self
            .reinforce_cost(unit_id, elite)
            .ok_or("Nie można uzupełnić tej jednostki.")?;

        let prestige = match side {
            Side::Player => &mut self.player_prestige,
            Side::Enemy => &mut self.enemy_prestige,
        };
        if *prestige < cost {
            return Err(format!("Za mało prestiżu (wymagane: {}).", cost));
        }
        *prestige -= cost;

        let gain = if supply < 100 {
            (missing + 1) / 2
        } else {
            missing
        };
        if let Some(u) = self.unit_by_id_mut(unit_id) {
            let old_str = u.strength;
            let new_str = (old_str + gain).min(10);
            u.strength = new_str;
            if supply < 100 {
                let ammo_missing = (max_ammo - u.ammo).max(0);
                u.ammo = (u.ammo + (ammo_missing + 1) / 2).min(max_ammo);
                if max_fuel > 0 {
                    let fuel_missing = (max_fuel - u.fuel).max(0);
                    u.fuel = (u.fuel + (fuel_missing + 1) / 2).min(max_fuel);
                }
            } else {
                u.ammo = max_ammo;
                if max_fuel > 0 {
                    u.fuel = max_fuel;
                }
            }
            u.has_moved = true;
            u.has_attacked = true;
            u.movement_left = 0;
            if !elite && new_str > 0 {
                u.experience = (u.experience * old_str) / new_str;
            }
        }
        let supply_note = if supply < 100 {
            " [zaopatrzenie 50%]"
        } else {
            ""
        };
        self.push_log(format!(
            "{}: uzupełnienia {} (+{}, -{} prestiżu){}.",
            name,
            if elite { "elitarne" } else { "regularne" },
            gain,
            cost,
            supply_note
        ));
        Ok(())
    }

    pub fn resupply_unit(&mut self, unit_id: u32) -> Result<(), String> {
        let (has_acted, max_ammo, cur_ammo, max_fuel, cur_fuel, is_air, can_air_sup, carrier_cap, name) = {
            let u = self.unit_by_id(unit_id).ok_or("Brak jednostki")?;
            let ut = self.unit_type(&u.type_id);
            (
                u.has_moved || u.has_attacked,
                ut.ammo,
                u.ammo,
                self.unit_max_fuel(u),
                u.fuel,
                ut.is_air(),
                self.can_air_resupply(u),
                ut.carrier_capable,
                u.name.clone(),
            )
        };
        if has_acted {
            return Err("Jednostka już działała w tej turze.".to_string());
        }
        if is_air && !can_air_sup {
            return Err(if carrier_cap {
                "Samolot pokładowy może uzupełniać paliwo/amunicję wyłącznie nad własnym Lotniskiem lub Lotniskowcem!".to_string()
            } else {
                "Samolot naziemny może uzupełniać paliwo/amunicję wyłącznie nad własnym Lotniskiem!".to_string()
            });
        }
        let supply = self.supply_level(unit_id);
        if !is_air && supply == 0 {
            return Err("Brak zaopatrzenia — jednostka jest okrążona!".to_string());
        }
        if cur_ammo >= max_ammo && (max_fuel <= 0 || cur_fuel >= max_fuel) {
            return Err("Amunicja i paliwo są już pełne.".to_string());
        }
        let new_ammo = if !is_air && supply < 100 {
            (cur_ammo + ((max_ammo - cur_ammo) + 1) / 2).min(max_ammo)
        } else {
            max_ammo
        };
        let new_fuel = if max_fuel <= 0 {
            0
        } else if !is_air && supply < 100 {
            (cur_fuel + ((max_fuel - cur_fuel) + 1) / 2).min(max_fuel)
        } else {
            max_fuel
        };
        if let Some(u) = self.unit_by_id_mut(unit_id) {
            u.ammo = new_ammo;
            if max_fuel > 0 {
                u.fuel = new_fuel;
            }
            u.has_moved = true;
            u.has_attacked = true;
            u.movement_left = 0;
        }
        self.push_log(format!(
            "{}: uzupełniono zapasy (amun. {}/{}{}{}).",
            name,
            new_ammo,
            max_ammo,
            if max_fuel > 0 {
                format!(", paliwo {}/{}", new_fuel, max_fuel)
            } else {
                String::new()
            },
            if !is_air && supply < 100 {
                " [zaopatrzenie 50%]"
            } else {
                ""
            }
        ));
        Ok(())
    }

    /// Returns empty friendly deployment hexes for `side`.
    pub fn available_deploy_hexes(&self, side: Side) -> Vec<Hex> {
        self.objectives
            .values()
            .filter(|o| o.owner == Some(side) && o.is_deploy_hex)
            .map(|o| o.pos)
            .filter(|&pos| self.unit_at(pos).is_none())
            .collect()
    }

    /// Returns purchasable unit types for `side` (filtered by scenario year).
    pub fn purchasable_units(&self, side: Side) -> Vec<&UnitType> {
        let faction_id = match side {
            Side::Player => &self.campaign.meta.player_faction.id,
            Side::Enemy => &self.campaign.meta.enemy_faction.id,
        };
        let year = self.scenario.year();
        self.campaign
            .unit_list
            .iter()
            .filter(|ut| {
                (ut.faction == *faction_id || ut.faction == "any")
                    && ut.cost > 0
                    && !ut.is_transport()
                    && ut.is_available_in_year(year)
            })
            .collect()
    }

    pub fn purchase_unit(&mut self, side: Side, type_id: &str, deploy_hex: Hex) -> Result<(), String> {
        let ut = self
            .campaign
            .unit_types
            .get(type_id)
            .ok_or("Nieznany typ jednostki.")?
            .clone();

        let actual_hex = if ut.is_air() {
            // Aircraft launch over a friendly Airfield, or (if carrier_capable) over a friendly Carrier
            let valid_airfield = self.is_friendly_airfield(deploy_hex, side);
            let valid_carrier = ut.carrier_capable && self.is_friendly_carrier_nearby(deploy_hex, side);
            if !valid_airfield && !valid_carrier {
                return Err(if ut.carrier_capable {
                    "Samoloty pokładowe można wystawiać wyłącznie na własnym Lotnisku lub przy Lotniskowcu.".to_string()
                } else {
                    "Samoloty naziemne można wystawiać wyłącznie na własnym Lotnisku.".to_string()
                });
            }
            if self.unit_at_exact_layer(deploy_hex, true).is_some() {
                return Err("Przestrzeń powietrzna nad tym polem jest już zajęta.".to_string());
            }
            deploy_hex
        } else {
            let obj = self
                .objectives
                .get(&deploy_hex)
                .ok_or("To pole nie jest punktem mobilizacji.")?;
            if obj.owner != Some(side) || !obj.is_deploy_hex {
                return Err("To pole nie jest Twoim punktem mobilizacji.".to_string());
            }
            if self.unit_at_exact_layer(deploy_hex, false).is_some() {
                return Err("Pole mobilizacji jest zajęte.".to_string());
            }
            // Naval units launch directly on water/river deploy hexes or on an adjacent free water/river hex (port)
            if ut.class == UnitClass::Naval {
                if self.terrain_at(deploy_hex).move_cost(UnitClass::Naval).is_some() {
                    deploy_hex
                } else {
                    deploy_hex
                        .neighbors()
                        .into_iter()
                        .find(|&nb| {
                            self.in_bounds(nb)
                                && self.unit_at_exact_layer(nb, false).is_none()
                                && self.terrain_at(nb).move_cost(UnitClass::Naval).is_some()
                        })
                        .ok_or("Okręty można wodować wyłącznie w porcie (przy polu wody lub rzeki).")?
                }
            } else {
                if self.terrain_at(deploy_hex).move_cost(ut.class).is_none() {
                    return Err("To pole mobilizacji jest nieprzejezdne dla tego typu jednostki.".to_string());
                }
                deploy_hex
            }
        };

        let prestige = match side {
            Side::Player => &mut self.player_prestige,
            Side::Enemy => &mut self.enemy_prestige,
        };
        if *prestige < ut.cost {
            return Err(format!("Za mało prestiżu (koszt: {}).", ut.cost));
        }
        *prestige -= ut.cost;

        let id = self.next_unit_id;
        self.next_unit_id += 1;
        let name = format!("{} #{}", ut.name, id);
        let core_count = self
            .units
            .iter()
            .filter(|u| u.side == Side::Player && u.is_core && u.strength > 0)
            .count();
        let is_core = side == Side::Player && core_count < crate::app::MAX_CORE_UNITS;
        self.units.push(Unit {
            id,
            type_id: ut.id.clone(),
            side,
            name: name.clone(),
            pos: actual_hex,
            strength: 10,
            ammo: ut.ammo,
            experience: 0,
            entrenchment: 0,
            has_moved: true,
            has_attacked: true,
            suppressed: 0,
            is_core,
            movement_left: 0,
            fuel: ut.fuel,
            transport_id: None,
            embarked: false,
        });

        let tag = if side == Side::Player {
            if is_core { " [RDZEŃ]" } else { " [POMOCN.]" }
        } else {
            ""
        };
        self.push_log(format!("Zwerbowano {}{} (-{} prestiżu).", name, tag, ut.cost));
        self.recompute_visibility();
        Ok(())
    }

    /// Extracts surviving player CORE units to carry over into the Campaign HQ / next battle.
    /// In special auxiliary-only battles (`deploy_core_army == false`, e.g. pure naval battles),
    /// returns the resting land Core Army preserved intact.
    pub fn extract_core_army(&self) -> Vec<CoreUnit> {
        if !self.scenario.deploy_core_army {
            return self.preserved_core.clone();
        }
        self.units
            .iter()
            .filter(|u| u.side == Side::Player && u.is_core && u.strength > 0)
            .map(|u| CoreUnit {
                type_id: u.type_id.clone(),
                name: u.name.clone(),
                strength: u.strength,
                experience: u.experience,
                transport_id: u.transport_id.clone(),
            })
            .collect()
    }

    /// Buys or upgrades an organic transport for a player unit on the battlefield (near a friendly deploy hex).
    pub fn assign_transport(&mut self, unit_id: u32, transport_type_id: &str) -> Result<(), String> {
        let (pos, side, has_acted, base_id, cur_tr_id, name) = {
            let u = self.unit_by_id(unit_id).ok_or("Brak jednostki.")?;
            (
                u.pos,
                u.side,
                u.has_moved || u.has_attacked,
                u.type_id.clone(),
                u.transport_id.clone(),
                u.name.clone(),
            )
        };
        if side != Side::Player {
            return Err("Można przydzielać transport tylko własnym jednostkom.".to_string());
        }
        if has_acted {
            return Err("Jednostka już działała w tej turze.".to_string());
        }
        let base_ut = self.unit_type(&base_id).clone();
        if !base_ut.can_have_transport() {
            return Err("Ta klasa jednostki nie może korzystać z transportu organicznego.".to_string());
        }
        let near_supply = self.objectives.values().any(|o| {
            o.owner == Some(Side::Player)
                && (o.is_deploy_hex || o.pos == pos)
                && o.pos.distance(pos) <= 1
        });
        if !near_supply {
            return Err("Zakup transportu w bitwie wymaga stania przy własnym punkcie mobilizacji (+).".to_string());
        }
        let new_tr = self
            .campaign
            .unit_types
            .get(transport_type_id)
            .ok_or("Nieznany typ transportu.")?
            .clone();
        if !new_tr.is_transport() {
            return Err("Wybrany typ nie jest transportem.".to_string());
        }
        if cur_tr_id.as_deref() == Some(transport_type_id) {
            return Err("Jednostka posiada już ten transport.".to_string());
        }
        let cost = if let Some(old_id) = cur_tr_id.as_deref() {
            if let Some(old_tr) = self.campaign.unit_types.get(old_id) {
                (new_tr.cost - old_tr.cost / 2).max(20)
            } else {
                new_tr.cost
            }
        } else {
            new_tr.cost
        };
        if self.player_prestige < cost {
            return Err(format!("Za mało prestiżu (wymagane: {}).", cost));
        }
        self.player_prestige -= cost;
        let new_max_fuel = base_ut.fuel.max(new_tr.fuel);
        if let Some(u) = self.unit_by_id_mut(unit_id) {
            u.transport_id = Some(new_tr.id.clone());
            if new_max_fuel > 0 {
                u.fuel = new_max_fuel;
            }
            u.has_moved = true;
            u.has_attacked = true;
        }
        self.push_log(format!(
            "{}: przydzielono transport {} (-{} prestiżu)!",
            name, new_tr.name, cost
        ));
        Ok(())
    }

    /// Returns available upgrade target unit types (and organic transports, if eligible) and their prestige cost for `unit_id`.
    pub fn upgrade_options(&self, unit_id: u32) -> Vec<(String, i32)> {
        let Some(u) = self.unit_by_id(unit_id) else {
            return Vec::new();
        };
        let from = self.unit_type(&u.type_id);
        let year = self.scenario.year();
        let mut opts: Vec<(String, i32)> = from
            .upgrades_to
            .iter()
            .filter_map(|tid| {
                let to = self.campaign.unit_types.get(tid)?;
                if !to.is_available_in_year(year) {
                    return None;
                }
                Some((tid.clone(), upgrade_cost(from, to)))
            })
            .collect();
        if from.can_have_transport() {
            let old_tr_cost = u
                .transport_id
                .as_deref()
                .and_then(|id| self.campaign.unit_types.get(id))
                .map(|t| t.cost)
                .unwrap_or(0);
            for tr in self.available_transports(u.side) {
                if u.transport_id.as_deref() == Some(tr.id.as_str()) {
                    continue;
                }
                let cost = if old_tr_cost > 0 {
                    (tr.cost - old_tr_cost / 2).max(20)
                } else {
                    tr.cost
                };
                opts.push((tr.id.clone(), cost));
            }
        }
        opts
    }

    /// Upgrades a player unit (or assigns/upgrades its organic transport) on the battlefield.
    pub fn upgrade_unit(&mut self, unit_id: u32, target_type_id: &str) -> Result<(), String> {
        if self
            .campaign
            .unit_types
            .get(target_type_id)
            .map(|t| t.is_transport())
            .unwrap_or(false)
        {
            return self.assign_transport(unit_id, target_type_id);
        }
        let (pos, side, has_acted, from_id, name) = {
            let u = self.unit_by_id(unit_id).ok_or("Brak jednostki.")?;
            (
                u.pos,
                u.side,
                u.has_moved || u.has_attacked,
                u.type_id.clone(),
                u.name.clone(),
            )
        };
        if side != Side::Player {
            return Err("Można ulepszać tylko własne jednostki.".to_string());
        }
        if has_acted {
            return Err("Jednostka już działała w tej turze.".to_string());
        }
        let near_supply = self.objectives.values().any(|o| {
            o.owner == Some(Side::Player)
                && (o.is_deploy_hex || o.pos == pos)
                && o.pos.distance(pos) <= 1
        });
        if !near_supply {
            return Err("Ulepszenie w trakcie bitwy wymaga stania przy własnym punkcie mobilizacji (+).".to_string());
        }

        let from = self.unit_type(&from_id).clone();
        if !from.upgrades_to.iter().any(|id| id == target_type_id) {
            return Err("Ta jednostka nie może zostać ulepszona do wybranego typu.".to_string());
        }
        let to = self
            .campaign
            .unit_types
            .get(target_type_id)
            .ok_or("Nieznany typ docelowy.")?
            .clone();
        let cost = upgrade_cost(&from, &to);
        if self.player_prestige < cost {
            return Err(format!("Za mało prestiżu (wymagane: {}).", cost));
        }

        self.player_prestige -= cost;
        if let Some(u) = self.unit_by_id_mut(unit_id) {
            u.type_id = to.id.clone();
            u.ammo = to.ammo;
            u.has_moved = true;
            u.has_attacked = true;
        }
        self.push_log(format!(
            "{} ulepszono do {} (-{} prestiżu)!",
            name, to.name, cost
        ));
        self.recompute_visibility();
        Ok(())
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
            rng_state: saved.rng_state,
        };
        state.recompute_visibility();
        state
    }

    /// Handles end-of-turn air fuel consumption, automatic airfield/carrier refueling, and out-of-fuel crashes.
    fn process_turn_end_fuel(&mut self, side: Side) {
        let air_states: Vec<(u32, String, bool, bool, i32, i32)> = self
            .units
            .iter()
            .filter(|u| u.side == side && u.strength > 0)
            .filter_map(|u| {
                let ut = self.unit_type(&u.type_id);
                // Only aircraft burn loiter fuel and crash on empty; ground vehicles simply halt until refueled!
                if !ut.is_air() || ut.fuel <= 0 {
                    return None;
                }
                Some((
                    u.id,
                    u.name.clone(),
                    self.can_air_resupply(u),
                    u.has_moved,
                    ut.fuel,
                    ut.ammo,
                ))
            })
            .collect();

        for (id, name, can_refuel, has_moved, max_fuel, max_ammo) in air_states {
            if can_refuel {
                if let Some(u) = self.unit_by_id_mut(id) {
                    u.fuel = max_fuel;
                    if !u.has_attacked {
                        u.ammo = max_ammo;
                    }
                }
            } else {
                let crashed = if let Some(u) = self.unit_by_id_mut(id) {
                    if !has_moved {
                        u.fuel = (u.fuel - 1).max(0);
                    }
                    if u.fuel <= 0 {
                        u.strength = 0;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if crashed {
                    self.push_log(format!("✈  {}: brak paliwa — maszyna rozbita!", name));
                }
            }
        }
        self.units.retain(|u| u.strength > 0);
    }

    pub fn end_player_turn(&mut self) {
        self.last_move = None;
        self.process_turn_end_fuel(Side::Player);
        // Dig in ground units that didn't move
        let terrain_caps: Vec<(u32, i32)> = self
            .units
            .iter()
            .filter(|u| u.side == Side::Player && !u.has_moved && !self.unit_is_air(u))
            .map(|u| (u.id, self.terrain_at(u.pos).max_entrenchment()))
            .collect();
        for (id, cap) in terrain_caps {
            if let Some(u) = self.unit_by_id_mut(id) {
                if u.entrenchment < cap {
                    u.entrenchment += 1;
                }
            }
        }

        self.active_side = Side::Enemy;
        let enemy_movs: Vec<(u32, i32)> = self
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy)
            .map(|u| (u.id, self.unit_type(&u.type_id).movement))
            .collect();
        for (id, mov) in enemy_movs {
            if let Some(u) = self.unit_by_id_mut(id) {
                u.has_moved = false;
                u.has_attacked = false;
                u.suppressed = 0;
                u.movement_left = mov;
            }
        }
        self.enemy_prestige += self.prestige_per_turn / 2;
    }

    pub fn end_enemy_turn(&mut self) {
        self.process_turn_end_fuel(Side::Enemy);
        // Dig in enemy ground units that didn't move
        let terrain_caps: Vec<(u32, i32)> = self
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy && !u.has_moved && !self.unit_is_air(u))
            .map(|u| (u.id, self.terrain_at(u.pos).max_entrenchment()))
            .collect();
        for (id, cap) in terrain_caps {
            if let Some(u) = self.unit_by_id_mut(id) {
                if u.entrenchment < cap {
                    u.entrenchment += 1;
                }
            }
        }

        self.turn += 1;
        self.active_side = Side::Player;
        self.player_prestige += self.prestige_per_turn;

        // Advance scripted or dynamic weather between turns
        let scripted_now = self
            .scenario
            .weather_events
            .iter()
            .find(|e| e.turn == self.turn)
            .cloned();
        if let Some(ev) = scripted_now {
            self.weather = ev.weather;
            if !ev.message.is_empty() {
                self.push_log(ev.message);
            } else {
                self.push_log(format!(
                    "Pogoda: {}{}.",
                    self.weather.icon(),
                    self.weather.label()
                ));
            }
        } else if self.scenario.weather_changes {
            let prev = self.weather;
            self.weather = self.next_weather;
            if self.weather != prev {
                self.push_log(format!(
                    "Pogoda: {}{}.",
                    self.weather.icon(),
                    self.weather.label()
                ));
            }
        }

        // Compute forecast for next turn (turn + 1)
        if let Some(next_ev) = self
            .scenario
            .weather_events
            .iter()
            .find(|e| e.turn == self.turn + 1)
        {
            self.next_weather = next_ev.weather;
        } else if self.scenario.weather_changes {
            let roll = self.next_rand();
            self.next_weather = self.weather.next_forecast(roll);
        } else {
            self.next_weather = self.weather;
        }

        let player_movs: Vec<(u32, i32)> = self
            .units
            .iter()
            .filter(|u| u.side == Side::Player)
            .map(|u| (u.id, self.unit_type(&u.type_id).movement))
            .collect();
        for (id, mov) in player_movs {
            if let Some(u) = self.unit_by_id_mut(id) {
                u.has_moved = false;
                u.has_attacked = false;
                u.suppressed = 0;
                u.movement_left = mov;
            }
        }

        self.spawn_reinforcements_for_turn(self.turn);
        self.recompute_visibility();
        self.check_outcome();

        if self.outcome == ScenarioOutcome::Ongoing {
            self.push_log(format!(
                "--- Tura {}/{} (+{} prestiżu) ---",
                self.turn, self.max_turns, self.prestige_per_turn
            ));
        }
    }

    fn spawn_reinforcements_for_turn(&mut self, turn: u32) {
        let player_faction_id = self.campaign.meta.player_faction.id.clone();
        let to_spawn: Vec<_> = self
            .scenario
            .reinforcements
            .iter()
            .filter(|r| r.turn == turn)
            .cloned()
            .collect();

        for r in to_spawn {
            let side = if r.faction == player_faction_id {
                Side::Player
            } else {
                Side::Enemy
            };
            let Some(ut) = self.campaign.unit_types.get(&r.unit_type).cloned() else {
                continue;
            };

            let target = Hex::new(r.col, r.row);
            let mut spawn_pos = None;
            'find: for radius in 0..=4 {
                for h in target.hexes_in_range(radius, |h| self.in_bounds(h)) {
                    if self.unit_at(h).is_none()
                        && self.terrain_at(h).move_cost(ut.class).is_some()
                    {
                        spawn_pos = Some(h);
                        break 'find;
                    }
                }
            }
            let Some(pos) = spawn_pos else {
                continue;
            };

            let id = self.next_unit_id;
            self.next_unit_id += 1;
            let name = if r.name.is_empty() {
                ut.name.clone()
            } else {
                r.name.clone()
            };
            let tr_fuel = r
                .transport
                .as_deref()
                .and_then(|tid| self.campaign.unit_types.get(tid))
                .map(|t| t.fuel)
                .unwrap_or(0);
            self.units.push(Unit {
                id,
                type_id: ut.id,
                side,
                name: name.clone(),
                pos,
                strength: r.strength.clamp(1, 10),
                ammo: ut.ammo,
                experience: r.experience,
                entrenchment: 0,
                has_moved: false,
                has_attacked: false,
                suppressed: 0,
                is_core: side == Side::Player && r.is_core,
                movement_left: ut.movement,
                fuel: ut.fuel.max(tr_fuel),
                transport_id: r.transport.clone(),
                embarked: r.embarked && r.transport.is_some(),
            });

            if !r.message.is_empty() {
                self.push_log(r.message);
            } else {
                let tag = if side == Side::Player {
                    "POSIŁKI"
                } else {
                    "ALARM (posiłki wroga)"
                };
                self.push_log(format!("{}: {} przybywa na pole bitwy!", tag, name));
            }
        }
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

fn calc_expected_damage(firing_strength: i32, attack: i32, defense: i32) -> i32 {
    if firing_strength <= 0 {
        return 0;
    }
    let diff = attack - defense;
    // Per-strength hit probability scaled cleanly for 1..=10 strength units
    let hit_rate = (0.30 + (diff as f64) * 0.045).clamp(0.05, 0.85);
    let expected = (firing_strength as f64 * hit_rate).round() as i32;
    expected.clamp(0, 10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::run_enemy_turn;
    use crate::data::load_all_campaigns;
    use std::path::Path;

    #[test]
    fn test_all_campaigns_load_and_validate() {
        let campaigns = load_all_campaigns(Path::new("campaigns")).expect("campaigns must load");
        assert!(!campaigns.is_empty(), "expected at least one campaign");

        for camp in &campaigns {
            assert!(!camp.scenarios.is_empty(), "campaign {} has no scenarios", camp.meta.id);
            for (idx, sc) in camp.scenarios.iter().enumerate() {
                let state = GameState::new(camp.clone(), idx, None);
                assert!(state.width > 0 && state.height > 0);
                for (r_idx, line) in sc.map.iter().enumerate() {
                    assert_eq!(
                        line.chars().count(),
                        state.width,
                        "row {} width mismatch in {}",
                        r_idx,
                        sc.id
                    );
                }

                let mut occupied: HashSet<(Hex, bool)> = HashSet::new();
                for u in &state.units {
                    assert!(
                        state.in_bounds(u.pos),
                        "unit {} out of bounds in {}",
                        u.name,
                        sc.id
                    );
                    let ut = camp
                        .unit_types
                        .get(&u.type_id)
                        .unwrap_or_else(|| panic!("unknown unit type {} in {}", u.type_id, sc.id));
                    assert!(
                        ut.class == UnitClass::Fortification
                            || state.terrain_at(u.pos).move_cost(ut.class).is_some(),
                        "unit {} placed on impassable terrain {:?} at {:?} in {}",
                        u.name,
                        state.terrain_at(u.pos),
                        u.pos,
                        sc.id
                    );
                    assert!(
                        occupied.insert((u.pos, ut.is_air())),
                        "overlapping unit at {:?} (air={}) in {}",
                        u.pos,
                        ut.is_air(),
                        sc.id
                    );
                }

                for r in &sc.reinforcements {
                    assert!(
                        state.in_bounds(Hex::new(r.col, r.row)),
                        "reinforcement {} out of bounds in {}",
                        r.name,
                        sc.id
                    );
                    assert!(
                        camp.unit_types.contains_key(&r.unit_type),
                        "unknown reinforcement unit type {} in {}",
                        r.unit_type,
                        sc.id
                    );
                }

                for obj in state.objectives.values() {
                    assert!(
                        state.in_bounds(obj.pos),
                        "objective {} out of bounds in {}",
                        obj.name,
                        sc.id
                    );
                }
            }
        }
    }

    fn campaign_by_id(id: &str) -> LoadedCampaign {
        load_all_campaigns(Path::new("campaigns"))
            .expect("campaigns must load")
            .into_iter()
            .find(|c| c.meta.id == id)
            .unwrap_or_else(|| panic!("campaign {} must exist", id))
    }

    #[test]
    fn test_gameplay_loop_fow_purchase_and_ai() {
        let camp = campaign_by_id("napoleonic");
        let mut game = GameState::new(camp.clone(), 0, None);

        // FoW should reveal some hexes but not the whole map
        assert!(!game.visible_hexes.is_empty());
        assert!(game.visible_hexes.len() < game.width * game.height);

        // Purchase a unit on open player deploy hex
        let deploy_hexes = game.available_deploy_hexes(Side::Player);
        assert!(!deploy_hexes.is_empty());
        let pre_count = game.units.len();
        game.purchase_unit(Side::Player, "fr_line_inf", deploy_hexes[0])
            .expect("purchase should succeed");
        assert_eq!(game.units.len(), pre_count + 1);

        // End player turn and run AI turn
        game.end_player_turn();
        run_enemy_turn(&mut game);
        assert_eq!(game.turn, 2);
        assert_eq!(game.active_side, Side::Player);

        // Core army carryover (only core units carry over; scenario auxiliaries deploy alongside them)
        let core = game.extract_core_army();
        assert!(!core.is_empty());
        let next_battle = GameState::new_with_core(camp.clone(), 1, Some(&core), Some(500));
        assert_eq!(
            next_battle
                .units
                .iter()
                .filter(|u| u.side == Side::Player && u.is_core)
                .count(),
            core.len()
        );
        assert!(
            next_battle
                .units
                .iter()
                .any(|u| u.side == Side::Player && !u.is_core),
            "expected at least one auxiliary unit in scenario 2"
        );
        // Validate upgrade chains for ALL campaigns (Napoleonic + Civil War + future)
        for c in load_all_campaigns(Path::new("campaigns")).unwrap() {
            for ut in &c.unit_list {
                for target in &ut.upgrades_to {
                    assert!(
                        c.unit_types.contains_key(target),
                        "invalid upgrade target {} on {} in {}",
                        target,
                        ut.id,
                        c.meta.id
                    );
                }
            }
        }
    }

    #[test]
    fn test_river_stops_movement_and_double_attack_blocked() {
        let camp = campaign_by_id("napoleonic");
        let mut game = GameState::new(camp.clone(), 0, None);
        game.fow_enabled = false;

        // Place a cavalry unit on (4, 1) next to river column 5 in Austerlitz
        // Row 1 col 5 is 'r' (River); cavalry should be able to enter (5,1) but NOT pass through to (6,1) via river!
        if let Some(u) = game.units.iter_mut().find(|u| u.side == Side::Player && u.type_id == "fr_hussar") {
            u.pos = Hex::new(4, 1);
            let uid = u.id;
            let reach = game.reachable_for_unit(uid);
            assert!(reach.contains_key(&Hex::new(5, 1)), "cavalry can enter river hex");
            // Artillery cannot enter river hexes at all
            assert!(TerrainType::River.move_cost(UnitClass::Artillery).is_none());
        }

        // Double attack guard
        let (att_id, def_id) = {
            let a = game.units.iter().find(|u| u.side == Side::Player).unwrap().id;
            let d = game.units.iter().find(|u| u.side == Side::Enemy).unwrap().id;
            (a, d)
        };
        if let Some(a) = game.unit_by_id_mut(att_id) {
            a.pos = Hex::new(8, 3);
            a.has_attacked = false;
        }
        if let Some(d) = game.unit_by_id_mut(def_id) {
            d.pos = Hex::new(9, 3);
            d.strength = 10;
        }
        assert!(game.resolve_combat(att_id, def_id, false).is_ok());
        // Second attack in the same turn must fail even if both survived
        if game.unit_by_id(att_id).is_some() && game.unit_by_id(def_id).is_some() {
            assert!(game.resolve_combat(att_id, def_id, false).is_err());
        }

        // Save/Load battle roundtrip
        let saved = game.to_saved_state();
        let restored = GameState::from_saved_state(camp, saved);
        assert_eq!(restored.turn, game.turn);
        assert_eq!(restored.units.len(), game.units.len());
        assert_eq!(restored.player_prestige, game.player_prestige);
    }

    #[test]
    fn test_undo_move_works_and_ambush_blocks_undo() {
        let camp = campaign_by_id("napoleonic");
        let mut game = GameState::new(camp, 0, None);

        // Pick a player unit, move it, and undo
        let uid = game
            .units
            .iter()
            .find(|u| u.side == Side::Player && u.type_id == "fr_old_guard")
            .unwrap()
            .id;
        let orig_pos = game.unit_by_id(uid).unwrap().pos;
        let reach = game.reachable_for_unit(uid);
        let dest = *reach.keys().next().unwrap();

        game.move_unit(uid, dest).expect("move should succeed");
        assert_eq!(game.unit_by_id(uid).unwrap().pos, dest);
        assert!(game.unit_by_id(uid).unwrap().has_moved);

        let (undone_id, back_pos) = game.undo_last_move().expect("undo should succeed");
        assert_eq!(undone_id, uid);
        assert_eq!(back_pos, orig_pos);
        assert_eq!(game.unit_by_id(uid).unwrap().pos, orig_pos);
        assert!(!game.unit_by_id(uid).unwrap().has_moved);

        // Second undo must fail
        assert!(game.undo_last_move().is_err());
    }

    #[test]
    fn test_defensive_artillery_support() {
        let camp = campaign_by_id("napoleonic");
        let mut game = GameState::new(camp, 0, None);
        game.fow_enabled = false;

        // Place a player infantry adjacent to an enemy infantry backed by an adjacent enemy artillery
        let att_id = game
            .units
            .iter()
            .find(|u| u.side == Side::Player && u.type_id == "fr_line_inf")
            .unwrap()
            .id;
        let def_id = game
            .units
            .iter()
            .find(|u| u.side == Side::Enemy && u.type_id == "co_line_inf")
            .unwrap()
            .id;
        let art_id = game
            .units
            .iter()
            .find(|u| u.side == Side::Enemy && u.type_id == "co_artillery")
            .unwrap()
            .id;

        game.unit_by_id_mut(att_id).unwrap().pos = Hex::new(11, 8);
        game.unit_by_id_mut(def_id).unwrap().pos = Hex::new(12, 8);
        game.unit_by_id_mut(art_id).unwrap().pos = Hex::new(13, 8);
        let art_ammo_before = game.unit_by_id(art_id).unwrap().ammo;

        let preview = game.preview_combat(att_id, def_id).expect("preview");
        assert_eq!(preview.support_artillery_id, Some(art_id));
        assert!(preview.expected_support_loss > 0);

        game.resolve_combat(att_id, def_id, false).expect("combat");
        assert_eq!(
            game.unit_by_id(art_id).unwrap().ammo,
            art_ammo_before - 1,
            "supporting artillery must consume 1 ammo"
        );

        // If artillery has 0 ammo, it cannot support
        game.unit_by_id_mut(art_id).unwrap().ammo = 0;
        if let Some(a) = game.unit_by_id_mut(att_id) {
            a.has_attacked = false;
            a.strength = 10;
        }
        if let Some(d) = game.unit_by_id_mut(def_id) {
            d.strength = 10;
        }
        let preview_no_ammo = game.preview_combat(att_id, def_id).expect("preview");
        assert_eq!(preview_no_ammo.support_artillery_id, None);
    }

    #[test]
    fn test_panzer_general_universal_mechanics() {
        let nap = campaign_by_id("napoleonic");
        let mut game = GameState::new(nap.clone(), 0, None);
        game.fow_enabled = false;

        // 1. Deployment phase: redeploy/swap player unit inside deployment zone
        game.enter_deployment_phase();
        assert!(game.deployment_phase);
        let p_unit_id = game.units.iter().find(|u| u.side == Side::Player).unwrap().id;
        let orig_pos = game.unit_by_id(p_unit_id).unwrap().pos;
        let alt_hex = *game
            .deployment_hexes
            .iter()
            .find(|&&h| h != orig_pos && game.unit_at(h).is_none() && game.terrain_at(h).move_cost(UnitClass::Infantry).is_some())
            .expect("need free deployment hex");
        game.redeploy_unit(p_unit_id, alt_hex).expect("redeploy should succeed");
        assert_eq!(game.unit_by_id(p_unit_id).unwrap().pos, alt_hex);
        game.finish_deployment();
        assert!(!game.deployment_phase);

        // 2. Recon Move (multi-hop movement for Skirmisher)
        let recon_id = game
            .units
            .iter()
            .find(|u| u.side == Side::Player && game.unit_type(&u.type_id).class == UnitClass::Skirmisher)
            .unwrap()
            .id;
        // Move to open plain with no adjacent enemies
        game.unit_by_id_mut(recon_id).unwrap().pos = Hex::new(2, 6);
        game.unit_by_id_mut(recon_id).unwrap().has_moved = false;
        game.unit_by_id_mut(recon_id).unwrap().movement_left = 4;
        // Clear any units near (2,6)..(4,6)
        game.units.retain(|u| u.id == recon_id || u.pos.distance(Hex::new(3, 6)) > 2);
        let hop1 = Hex::new(3, 6);
        game.move_unit(recon_id, hop1).expect("recon hop 1");
        let after_hop1 = game.unit_by_id(recon_id).unwrap();
        assert!(!after_hop1.has_moved, "skirmisher should still be able to move after 1-cost hop");
        assert!(after_hop1.movement_left > 0);
        let hop2 = Hex::new(4, 6);
        game.move_unit(recon_id, hop2).expect("recon hop 2");

        // 3. Supply / Encirclement (0 enemies = 100%, 1 enemy = 50%, 2 enemies = 0% blocks reinforce)
        let mut game2 = GameState::new(nap.clone(), 0, None);
        game2.fow_enabled = false;
        let u_id = game2.units.iter().find(|u| u.side == Side::Player).unwrap().id;
        let enemies: Vec<u32> = game2.units.iter().filter(|u| u.side == Side::Enemy).map(|u| u.id).collect();
        let center = Hex::new(10, 7);
        game2.units.retain(|u| u.id == u_id || u.id == enemies[0] || u.id == enemies[1]);
        game2.unit_by_id_mut(u_id).unwrap().pos = center;
        game2.unit_by_id_mut(u_id).unwrap().strength = 6;
        game2.unit_by_id_mut(enemies[0]).unwrap().pos = Hex::new(1, 1);
        game2.unit_by_id_mut(enemies[1]).unwrap().pos = Hex::new(1, 2);
        assert_eq!(game2.supply_level(u_id), 100);

        let nbs = center.neighbors();
        game2.unit_by_id_mut(enemies[0]).unwrap().pos = nbs[0];
        assert_eq!(game2.supply_level(u_id), 50);

        game2.unit_by_id_mut(enemies[1]).unwrap().pos = nbs[3];
        assert_eq!(game2.supply_level(u_id), 0);
        assert!(game2.reinforce_unit(u_id, false).is_err(), "encircled unit must not reinforce");

        // 4. Weather effects (spotting & attack penalty)
        assert_eq!(Weather::Clear.spotting_penalty(), 0);
        assert_eq!(Weather::Rain.spotting_penalty(), 1);
        assert_eq!(Weather::Mud.attack_penalty(), 1);
        assert_eq!(Weather::Snow.extra_move_cost(TerrainType::Clear, UnitClass::Infantry), 1);
        assert_eq!(Weather::Snow.extra_move_cost(TerrainType::Road, UnitClass::Infantry), 0);

        // 5. Overstrength carryover (strength 12 preserved into next battle)
        let over_core = vec![CoreUnit {
            type_id: "fr_line_inf".to_string(),
            name: "1. Weterani".to_string(),
            strength: 12,
            experience: 300,
            transport_id: None,
        }];
        assert_eq!(over_core[0].max_overstrength(), 13);
        let os_battle = GameState::new_with_core(nap.clone(), 1, Some(&over_core), Some(500));
        let deployed_os = os_battle
            .units
            .iter()
            .find(|u| u.name == "1. Weterani")
            .expect("overstrength unit deployed");
        assert_eq!(deployed_os.strength, 12);

        // 6. Branching campaign routing
        let mut branch_game = GameState::new(nap.clone(), 0, None);
        branch_game.scenario.next_on_major = Some(nap.scenarios[2].id.clone());
        branch_game.scenario.next_on_minor = Some(nap.scenarios[1].id.clone());
        branch_game.outcome = ScenarioOutcome::MajorVictory;
        assert_eq!(branch_game.next_scenario_index(), Some(2));
        branch_game.outcome = ScenarioOutcome::MinorVictory;
        assert_eq!(branch_game.next_scenario_index(), Some(1));

        // 7. Scripted historical weather transitions between turns (Austerlitz: Overcast -> Clear on turn 4)
        let mut w_game = GameState::new(nap.clone(), 0, None);
        assert_eq!(w_game.weather, Weather::Overcast);
        w_game.end_enemy_turn(); // turn 2
        assert_eq!(w_game.weather, Weather::Overcast);
        w_game.end_enemy_turn(); // turn 3 -> forecast should show Clear for turn 4
        assert_eq!(w_game.weather, Weather::Overcast);
        assert_eq!(w_game.next_weather, Weather::Clear);
        w_game.end_enemy_turn(); // turn 4 -> Sun of Austerlitz!
        assert_eq!(w_game.weather, Weather::Clear);

        // 8. Naval movement rules (Water=1, River/Bridge=2, Land=impassable) & Civil War Hampton Roads monitor
        assert_eq!(TerrainType::Water.move_cost(UnitClass::Naval), Some(1));
        assert_eq!(TerrainType::River.move_cost(UnitClass::Naval), Some(2));
        assert_eq!(TerrainType::Bridge.move_cost(UnitClass::Naval), Some(2));
        assert_eq!(TerrainType::Clear.move_cost(UnitClass::Naval), None);
        assert_eq!(TerrainType::Forest.move_cost(UnitClass::Naval), None);
        assert_eq!(TerrainType::Fort.move_cost(UnitClass::Naval), None);

        let cw = campaign_by_id("civil_war");
        // Light cavalry (spotting >= 4) also has Recon Move, whereas heavy cuirassiers do not
        assert!(nap.unit_types["fr_hussar"].has_recon_move());
        assert!(!nap.unit_types["fr_cuirassier"].has_recon_move());
        assert!(cw.unit_types["us_cavalry"].has_recon_move());

        let hr_idx = cw
            .scenarios
            .iter()
            .position(|s| s.id == "hampton_roads_1862")
            .expect("hampton_roads_1862 must exist");
        let hr = GameState::new(cw, hr_idx, None);
        let monitor_id = hr
            .units
            .iter()
            .find(|u| u.type_id == "us_monitor")
            .expect("USS Monitor must be present")
            .id;
        let naval_reach = hr.reachable_for_unit(monitor_id);
        assert!(!naval_reach.is_empty(), "USS Monitor must be able to sail in Hampton Roads");
        assert!(
            naval_reach
                .keys()
                .all(|&h| hr.terrain_at(h).move_cost(UnitClass::Naval).is_some()),
            "Naval unit must never reach land hexes"
        );
    }

    /// Tactical player bot for automated playtesting & scenario balance checks.
    fn play_tactical_player_turn(game: &mut GameState) {
        // Recruit a replacement unit in battle if player has spare prestige and open deploy hex
        let p_count = game.units.iter().filter(|u| u.side == Side::Player && u.strength > 0).count();
        if p_count < 10 && game.player_prestige >= 220 {
            if let Some(hex) = game.available_deploy_hexes(Side::Player).into_iter().next() {
                if let Some(tid) = game
                    .purchasable_units(Side::Player)
                    .into_iter()
                    .find(|u| u.class == UnitClass::Infantry && u.cost >= 100 && u.cost <= game.player_prestige)
                    .map(|u| u.id.clone())
                {
                    let _ = game.purchase_unit(Side::Player, &tid, hex);
                }
            }
        }

        // Order: Artillery & Naval bombard first, then Skirmishers/Cavalry, then Infantry
        let mut ids: Vec<u32> = game
            .units
            .iter()
            .filter(|u| u.side == Side::Player && u.strength > 0)
            .map(|u| u.id)
            .collect();
        ids.sort_by_key(|&id| {
            let cls = game.unit_type(&game.unit_by_id(id).unwrap().type_id).class;
            match cls {
                UnitClass::Artillery | UnitClass::Naval => 0,
                UnitClass::Skirmisher => 1,
                UnitClass::Cavalry => 2,
                _ => 3,
            }
        });

        for uid in ids {
            if game.outcome != ScenarioOutcome::Ongoing {
                return;
            }
            let Some(u) = game.unit_by_id(uid).cloned() else {
                continue;
            };
            if u.ammo <= 0 {
                let _ = game.resupply_unit(uid);
                continue;
            }
            if u.strength <= 5 && game.supply_level(uid) >= 50 {
                if let Some(cost) = game.reinforce_cost(uid, true) {
                    if game.player_prestige >= cost && game.reinforce_unit(uid, true).is_ok() {
                        continue;
                    }
                } else if let Some(cost) = game.reinforce_cost(uid, false) {
                    if game.player_prestige >= cost && game.reinforce_unit(uid, false).is_ok() {
                        continue;
                    }
                }
            }

            let ut = game.unit_type(&u.type_id).clone();

            // Helper: best attack target from current hex
            let best_target = |g: &GameState, attacker_id: u32| -> Option<(u32, i32)> {
                g.attackable_targets(attacker_id)
                    .into_iter()
                    .filter_map(|tid| {
                        let p = g.preview_combat(attacker_id, tid)?;
                        let def = g.unit_by_id(tid)?;
                        let mut score = p.expected_defender_loss * 12 - p.expected_attacker_loss * 10;
                        if p.expected_defender_loss >= def.strength {
                            score += 25;
                        }
                        if p.defender_trapped {
                            score += 18;
                        }
                        if !p.retaliates {
                            score += 15;
                        }
                        Some((tid, score))
                    })
                    .max_by_key(|&(_, s)| s)
            };

            // Ranged units fire first if target in range
            if ut.range >= 2 {
                if let Some((tid, score)) = best_target(game, uid) {
                    if score >= 0 {
                        let _ = game.resolve_combat(uid, tid, false);
                        continue;
                    }
                }
            }

            // Capture an enemy victory hex immediately if reachable
            let reach = game.reachable_for_unit(uid);
            if ut.can_capture {
                if let Some(&cap) = reach.keys().find(|&&h| {
                    game.objectives
                        .get(&h)
                        .map(|o| o.is_victory_hex && o.owner != Some(Side::Player))
                        .unwrap_or(false)
                }) {
                    if game.move_unit(uid, cap).is_ok() {
                        if let Some((tid, score)) = best_target(game, uid) {
                            if score >= -4 {
                                let _ = game.resolve_combat(uid, tid, false);
                            }
                        }
                        continue;
                    }
                }
            }

            // Attack from current position if very favorable
            if let Some((tid, score)) = best_target(game, uid) {
                if score >= 8 {
                    let _ = game.resolve_combat(uid, tid, false);
                    continue;
                }
            }

            // Otherwise advance toward nearest enemy victory hex (or enemy unit for naval/artillery)
            if !reach.is_empty() {
                let goal = game
                    .objectives
                    .values()
                    .filter(|o| o.is_victory_hex && o.owner != Some(Side::Player))
                    .map(|o| o.pos)
                    .min_by_key(|&p| u.pos.distance(p))
                    .or_else(|| {
                        game.units
                            .iter()
                            .filter(|e| e.side == Side::Enemy && e.strength > 0)
                            .map(|e| e.pos)
                            .min_by_key(|&p| u.pos.distance(p))
                    });

                if let Some(goal_pos) = goal {
                    let desired_dist = if ut.range >= 2 { ut.range } else { 1 };
                    let best_hex = reach
                        .keys()
                        .copied()
                        .min_by_key(|&h| {
                            let d = h.distance(goal_pos);
                            let dist_err = (d - desired_dist).abs();
                            let terrain_pen = if game.terrain_at(h) == TerrainType::River && ut.class != UnitClass::Naval {
                                3
                            } else {
                                0
                            };
                            (dist_err * 3 + d + terrain_pen, -game.terrain_at(h).defense_bonus())
                        });
                    if let Some(dest) = best_hex {
                        let _ = game.move_unit(uid, dest);
                        if let Some((tid, score)) = best_target(game, uid) {
                            if score >= -2 {
                                let _ = game.resolve_combat(uid, tid, false);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn playtest_balance_report() {
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();

        // 1. Detailed turn-by-turn playtest of Fort Henry & Donelson (Naval + Weather + Land)
        let cw = campaign_by_id("civil_war");
        let mut g = GameState::new(cw, 1, None);
        g.fow_enabled = false;
        println!("\n=== SZCZEGÓŁOWY PLAYTEST: {} ===", g.scenario.name);
        while g.outcome == ScenarioOutcome::Ongoing && g.turn <= g.max_turns + 1 {
            let t = g.turn;
            let w = g.weather.label();
            play_tactical_player_turn(&mut g);
            if g.outcome == ScenarioOutcome::Ongoing {
                g.end_player_turn();
                run_enemy_turn(&mut g);
            }
            let p_cnt = g.units.iter().filter(|u| u.side == Side::Player && u.strength > 0).count();
            let e_cnt = g.units.iter().filter(|u| u.side == Side::Enemy && u.strength > 0).count();
            let (own, tot) = g.victory_hex_counts();
            println!(
                "  Tura {:>2}/{:<2} | Pogoda: {:<10} | Cele: {}/{} | USA: {:>2} | CSA: {:>2} | Prestiż: {:>4} | Wynik: {:?}",
                t, g.max_turns, w, own, tot, p_cnt, e_cnt, g.player_prestige, g.outcome
            );
        }

        // 2. Balance sweep across ALL 19 scenarios
        println!("\n=== RAPORT BALANSU WSZYSTKICH 19 SCENARIUSZY (BOT GRACZA vs AI) ===");
        for camp in &campaigns {
            println!("\nKampania: {}", camp.meta.name);
            for (idx, sc) in camp.scenarios.iter().enumerate() {
                let mut st = GameState::new(camp.clone(), idx, None);
                st.fow_enabled = false;
                while st.outcome == ScenarioOutcome::Ongoing && st.turn <= st.max_turns + 1 {
                    play_tactical_player_turn(&mut st);
                    if st.outcome == ScenarioOutcome::Ongoing {
                        st.end_player_turn();
                        run_enemy_turn(&mut st);
                    }
                }
                let p_cnt = st.units.iter().filter(|u| u.side == Side::Player && u.strength > 0).count();
                let e_cnt = st.units.iter().filter(|u| u.side == Side::Enemy && u.strength > 0).count();
                let (own, tot) = st.victory_hex_counts();
                println!(
                    "  {:<28} | {:<12?} | Tura {:>2}/{:<2} (Maj<={:<2}) | Cele {}/{} | Gracz {:>2} vs AI {:>2} | P:{:>4}",
                    sc.name, st.outcome, st.turn.min(st.max_turns), st.max_turns, st.major_victory_turns, own, tot, p_cnt, e_cnt, st.player_prestige
                );
            }
        }
    }

    #[test]
    #[ignore]
    fn playtest_full_campaigns() {
        for camp_id in [
            "napoleonic",
            "civil_war",
            "punic_wars",
            "middle_earth",
            "crimean",
            "solar_expanse",
        ] {
            let camp = campaign_by_id(camp_id);
            println!("\n============================================================");
            println!("  SYMULACJA PEŁNEJ KAMPANII: {} ({})", camp.meta.name, camp.meta.years);
            println!("============================================================");

            let mut sc_idx = 0usize;
            let mut prestige = camp.scenarios[0].player_prestige;
            let mut core_army: Vec<CoreUnit> = Vec::new();
            let mut battle_num = 1usize;

            loop {
                let core_opt = if core_army.is_empty() {
                    None
                } else {
                    Some(core_army.as_slice())
                };
                let mut st = GameState::new_with_core(camp.clone(), sc_idx, core_opt, Some(prestige));
                st.fow_enabled = false;

                while st.outcome == ScenarioOutcome::Ongoing && st.turn <= st.max_turns + 1 {
                    play_tactical_player_turn(&mut st);
                    if st.outcome == ScenarioOutcome::Ongoing {
                        st.end_player_turn();
                        run_enemy_turn(&mut st);
                    }
                }

                let (own, tot) = st.victory_hex_counts();
                let survivors = st.extract_core_army();
                let avg_stars = if survivors.is_empty() {
                    0.0
                } else {
                    survivors.iter().map(|c| c.stars() as f64).sum::<f64>() / survivors.len() as f64
                };
                let max_str = survivors.iter().map(|c| c.strength).max().unwrap_or(0);
                let bonus = match st.outcome {
                    ScenarioOutcome::MajorVictory => 150,
                    ScenarioOutcome::MinorVictory => 80,
                    _ => 0,
                };
                prestige = st.player_prestige + bonus;

                println!(
                    "  Bitwa #{}: {:<26} | {:<12?} | Tura {:>2}/{:<2} | Cele {}/{} | Rdzeń: {:>2} (śr. {:.1}★, max siła {}) | P:{}",
                    battle_num,
                    st.scenario.name,
                    st.outcome,
                    st.turn.min(st.max_turns),
                    st.max_turns,
                    own,
                    tot,
                    survivors.len(),
                    avg_stars,
                    max_str,
                    prestige
                );

                if !matches!(st.outcome, ScenarioOutcome::MajorVictory | ScenarioOutcome::MinorVictory) {
                    println!("  >>> KAMPANIA ZATRZYMANA NA BITWIE: {}", st.scenario.name);
                    break;
                }

                let Some(next_idx) = st.next_scenario_index() else {
                    println!("  >>> TRIUMF! UKOŃCZONO CAŁĄ KAMPANIĘ ({} bitew)!", battle_num);
                    break;
                };

                // Simulate Campaign HQ between battles:
                // 1. Reinforce wounded core units (elite if >= 1 star, regular otherwise)
                core_army = survivors;
                let mut hq_actions = Vec::new();
                for cu in &mut core_army {
                    if cu.strength < 10 {
                        let ut_cost = camp.unit_types.get(&cu.type_id).map(|u| u.cost).unwrap_or(100);
                        let missing = 10 - cu.strength;
                        let elite = cu.stars() >= 1;
                        let base = ((ut_cost * missing) as f64 / 10.0).ceil() as i32;
                        let cost = if elite { (base * 3) / 2 } else { base }.max(10);
                        if prestige >= cost {
                            prestige -= cost;
                            if !elite {
                                cu.experience = (cu.experience * cu.strength) / 10;
                            }
                            cu.strength = 10;
                        }
                    }
                }
                // 2. First rebuild core army size up to at least 8 units so we don't enter big battles outnumbered
                let fid = camp.meta.player_faction.id.clone();
                if core_army.len() < 8 {
                    if let Some(inf) = camp
                        .unit_list
                        .iter()
                        .find(|u| u.faction == fid && u.class == UnitClass::Infantry && u.cost >= 100)
                    {
                        while core_army.len() < 8 && prestige >= inf.cost {
                            prestige -= inf.cost;
                            core_army.push(CoreUnit {
                                type_id: inf.id.clone(),
                                name: format!("Nowy {}", inf.name),
                                strength: 10,
                                experience: 0,
                                transport_id: None,
                            });
                            hq_actions.push(format!("Werbunek:{}", inf.short));
                        }
                    }
                }
                // 3. Upgrade core units along upgrades_to when affordable
                for cu in &mut core_army {
                    if let Some(from) = camp.unit_types.get(&cu.type_id).cloned() {
                        if let Some(target_id) = from.upgrades_to.first() {
                            if let Some(to) = camp.unit_types.get(target_id) {
                                let cost = upgrade_cost(&from, to);
                                if prestige >= cost + 80 {
                                    prestige -= cost;
                                    cu.type_id = to.id.clone();
                                    hq_actions.push(format!("Ulepszono→{}", to.short));
                                }
                            }
                        }
                    }
                }
                // 4. Overstrength veteran core units (up to +2 above 10 when affordable)
                for cu in &mut core_army {
                    if cu.strength >= 10 && cu.strength < cu.max_overstrength().min(13) {
                        if let Some(ut) = camp.unit_types.get(&cu.type_id) {
                            let cost = overstrength_step_cost(ut);
                            if prestige >= cost + 120 {
                                prestige -= cost;
                                cu.strength += 1;
                                hq_actions.push(format!("OS:{}/{}", cu.strength, cu.max_overstrength()));
                            }
                        }
                    }
                }

                if !hq_actions.is_empty() {
                    println!("      [Sztab HQ] {} | Prestiż po HQ: {}", hq_actions.join(", "), prestige);
                }

                sc_idx = next_idx;
                battle_num += 1;
            }
        }
    }

    #[test]
    fn test_air_layer_fuel_carriers_and_aa_mechanics() {
        use crate::data::{
            CampaignMeta, FactionInfo, LoadedCampaign, ObjectiveDef, ScenarioDef, SpriteKind,
            TerrainType, UnitClass, UnitType, Weather,
        };
        use std::collections::HashMap;
        use std::path::PathBuf;

        let make_ut = |id: &str,
                       faction: &str,
                       class: UnitClass,
                       soft: i32,
                       hard: i32,
                       air_att: i32,
                       def: i32,
                       air_def: Option<i32>,
                       mov: i32,
                       range: i32,
                       fuel: i32,
                       is_carrier: bool,
                       carrier_capable: bool,
                       sprite: SpriteKind| UnitType {
            id: id.to_string(),
            name: id.to_string(),
            short: id.chars().take(3).collect(),
            faction: faction.to_string(),
            class,
            cost: 150,
            soft_attack: soft,
            hard_attack: hard,
            air_attack: air_att,
            defense: def,
            close_defense: def,
            air_defense: air_def,
            initiative: 5,
            movement: mov,
            range,
            spotting: 3,
            ammo: 6,
            fuel,
            is_hard_target: false,
            can_capture: false,
            aura_bonus: 0,
            is_carrier,
            carrier_capable,
            available_from_year: None,
            sprite: Some(sprite),
            upgrades_to: Vec::new(),
            description: String::new(),
        };

        let unit_list = vec![
            make_ut("p_fighter", "p", UnitClass::AirFighter, 4, 2, 12, 8, Some(10), 6, 1, 8, false, true, SpriteKind::FighterPlane),
            make_ut("p_bomber", "p", UnitClass::AirBomber, 12, 10, 2, 7, Some(7), 5, 1, 8, false, false, SpriteKind::BomberPlane),
            make_ut("p_carrier", "p", UnitClass::Naval, 2, 2, 6, 9, Some(8), 4, 1, 0, true, false, SpriteKind::AircraftCarrier),
            make_ut("e_inf", "e", UnitClass::Infantry, 8, 3, 0, 8, Some(7), 3, 1, 0, false, false, SpriteKind::LineInfantry),
            make_ut("e_aa", "e", UnitClass::AntiAir, 4, 4, 11, 6, Some(8), 2, 2, 0, false, false, SpriteKind::AntiAirGun),
        ];
        let mut unit_types = HashMap::new();
        for u in &unit_list {
            unit_types.insert(u.id.clone(), u.clone());
        }

        let scenario = ScenarioDef {
            id: "air_test".to_string(),
            name: "Air Test".to_string(),
            date: "1940".to_string(),
            location: "Test Sector".to_string(),
            briefing: "Test".to_string(),
            historical_note: String::new(),
            max_turns: 10,
            major_victory_turns: 6,
            player_prestige: 500,
            enemy_prestige: 500,
            prestige_per_turn: 20,
            weather: Weather::Clear,
            weather_changes: false,
            weather_events: Vec::new(),
            next_on_major: None,
            next_on_minor: None,
            deploy_core_army: true,
            map: vec![
                "A.......".to_string(),
                "........".to_string(),
                "~~~~....".to_string(),
                "~~~~....".to_string(),
            ],
            objectives: vec![ObjectiveDef {
                col: 0,
                row: 0,
                name: "Airbase".to_string(),
                owner: "p".to_string(),
                is_victory_hex: true,
                is_deploy_hex: true,
                prestige_bonus: 50,
            }],
            units: Vec::new(),
            reinforcements: Vec::new(),
        };

        let camp = LoadedCampaign {
            dir: PathBuf::from("."),
            meta: CampaignMeta {
                id: "test_air".to_string(),
                name: "Test Air".to_string(),
                era: "Modern".to_string(),
                years: "1940".to_string(),
                description: String::new(),
                theme: crate::data::CampaignTheme::Land,
                player_faction: FactionInfo {
                    id: "p".to_string(),
                    name: "Player".to_string(),
                    short: "PLR".to_string(),
                    color: "blue".to_string(),
                },
                enemy_faction: FactionInfo {
                    id: "e".to_string(),
                    name: "Enemy".to_string(),
                    short: "ENM".to_string(),
                    color: "red".to_string(),
                },
                scenarios: vec!["air_test".to_string()],
            },
            unit_types,
            unit_list,
            scenarios: vec![scenario],
        };

        let mut gs = GameState::new_with_core(camp, 0, None, Some(500));
        gs.fow_enabled = false;
        gs.deployment_phase = false;

        let push_u = |gs: &mut GameState, type_id: &str, side: Side, pos: Hex, fuel: i32| -> u32 {
            let id = gs.next_unit_id;
            gs.next_unit_id += 1;
            let ut = gs.unit_type(type_id).clone();
            gs.units.push(Unit {
                id,
                type_id: type_id.to_string(),
                name: type_id.to_string(),
                side,
                pos,
                strength: 10,
                ammo: ut.ammo,
                fuel,
                experience: 0,
                entrenchment: 0,
                suppressed: 0,
                has_moved: false,
                movement_left: ut.movement,
                has_attacked: false,
                is_core: false,
                transport_id: None,
                embarked: false,
            });
            id
        };

        let _carrier_id = push_u(&mut gs, "p_carrier", Side::Player, Hex::new(1, 2), 0);
        let fighter_id = push_u(&mut gs, "p_fighter", Side::Player, Hex::new(2, 2), 3);
        let bomber_id = push_u(&mut gs, "p_bomber", Side::Player, Hex::new(2, 3), 3);
        let inf_id = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(4, 1), 0);
        let aa_id = push_u(&mut gs, "e_aa", Side::Enemy, Hex::new(5, 1), 0);

        // 1. Carrier-based fighter CAN resupply adjacent to carrier, land-based bomber CANNOT
        assert!(
            gs.can_air_resupply(gs.unit_by_id(fighter_id).unwrap()),
            "Carrier-based fighter should be able to resupply next to a friendly carrier"
        );
        assert!(
            !gs.can_air_resupply(gs.unit_by_id(bomber_id).unwrap()),
            "Land-based bomber must NOT resupply at an aircraft carrier"
        );
        gs.resupply_unit(fighter_id).expect("fighter resupply at carrier");
        assert_eq!(gs.unit_by_id(fighter_id).unwrap().fuel, 8);

        // 2. Dual-layer stacking: bomber flies directly onto enemy infantry hex (4, 1)
        assert_eq!(gs.terrain_at(Hex::new(0, 0)), TerrainType::Airfield);
        let reachable = gs.reachable_for_unit(bomber_id);
        assert!(
            reachable.contains_key(&Hex::new(4, 1)),
            "Bomber should be able to fly directly onto an occupied ground hex"
        );
        gs.move_unit(bomber_id, Hex::new(4, 1)).expect("bomber moves over infantry");
        assert_eq!(gs.unit_at_ground(Hex::new(4, 1)).map(|u| u.id), Some(inf_id));
        assert_eq!(gs.unit_at_air(Hex::new(4, 1)).map(|u| u.id), Some(bomber_id));

        // 3. Third stat pair & AA defensive support:
        //    - Enemy infantry (air_attack = 0) CANNOT actively attack the bomber
        //    - Bomber CAN attack the infantry underneath it; infantry does NOT retaliate
        //    - Adjacent enemy AA gun provides defensive support fire against the bomber!
        assert!(
            gs.attackable_targets(inf_id).is_empty(),
            "Ground infantry with air_attack = 0 must not actively attack aircraft"
        );
        let preview = gs
            .preview_combat(bomber_id, inf_id)
            .expect("bomber should be able to strike ground unit underneath");
        assert!(!preview.retaliates, "Infantry with air_attack=0 must not retaliate vs bomber");
        assert_eq!(
            preview.support_artillery_id,
            Some(aa_id),
            "Adjacent AntiAir gun should provide defensive support fire against attacking bomber"
        );
        assert!(preview.expected_support_loss > 0, "AA defensive support should inflict damage");

        // 4. Out-of-fuel crash: loitering aircraft with fuel = 1 away from airfield/carrier loses 1 fuel on turn end -> crashes
        if let Some(b) = gs.unit_by_id_mut(bomber_id) {
            b.fuel = 1;
            b.has_moved = false;
        }
        gs.end_player_turn();
        assert!(
            gs.unit_by_id(bomber_id).is_none(),
            "Aircraft running out of fuel away from airfield/carrier must crash"
        );
        // Fighter next to carrier should survive and stay refueled
        assert!(
            gs.unit_by_id(fighter_id).is_some(),
            "Carrier-based fighter next to friendly carrier must survive turn end"
        );
    }

    #[test]
    fn test_organic_transport_and_ground_fuel_mechanics() {
        use crate::data::{
            CampaignMeta, FactionInfo, LoadedCampaign, ObjectiveDef, ScenarioDef, SpriteKind,
            UnitClass, UnitType, Weather,
        };
        use std::collections::HashMap;
        use std::path::PathBuf;

        let make_ut = |id: &str,
                       faction: &str,
                       class: UnitClass,
                       soft: i32,
                       hard: i32,
                       def: i32,
                       mov: i32,
                       range: i32,
                       fuel: i32,
                       is_hard: bool,
                       sprite: SpriteKind| UnitType {
            id: id.to_string(),
            name: id.to_string(),
            short: id.chars().take(3).collect(),
            faction: faction.to_string(),
            class,
            cost: 100,
            soft_attack: soft,
            hard_attack: hard,
            air_attack: 0,
            defense: def,
            close_defense: def,
            air_defense: None,
            initiative: 5,
            movement: mov,
            range,
            spotting: 3,
            ammo: 6,
            fuel,
            is_hard_target: is_hard,
            can_capture: true,
            aura_bonus: 0,
            is_carrier: false,
            carrier_capable: false,
            available_from_year: None,
            sprite: Some(sprite),
            upgrades_to: Vec::new(),
            description: String::new(),
        };

        let unit_list = vec![
            make_ut("p_inf", "p", UnitClass::Infantry, 9, 4, 8, 2, 1, 0, false, SpriteKind::LineInfantry),
            make_ut("p_art", "p", UnitClass::Artillery, 10, 6, 4, 1, 2, 0, false, SpriteKind::FieldArtillery),
            make_ut("p_tank", "p", UnitClass::Armor, 10, 12, 10, 4, 1, 6, true, SpriteKind::Tank),
            make_ut("p_truck", "p", UnitClass::Transport, 0, 0, 1, 6, 1, 10, false, SpriteKind::TruckTransport),
            make_ut("e_inf", "e", UnitClass::Infantry, 9, 4, 8, 2, 1, 0, false, SpriteKind::LineInfantry),
        ];
        let mut unit_types = HashMap::new();
        for u in &unit_list {
            unit_types.insert(u.id.clone(), u.clone());
        }

        let scenario = ScenarioDef {
            id: "tr_test".to_string(),
            name: "Transport Test".to_string(),
            date: "1941".to_string(),
            location: "Test Highway".to_string(),
            briefing: "Test".to_string(),
            historical_note: String::new(),
            max_turns: 10,
            major_victory_turns: 6,
            player_prestige: 500,
            enemy_prestige: 500,
            prestige_per_turn: 20,
            weather: Weather::Clear,
            weather_changes: false,
            weather_events: Vec::new(),
            next_on_major: None,
            next_on_minor: None,
            deploy_core_army: true,
            map: vec![
                "==========".to_string(),
                "==========".to_string(),
                "==========".to_string(),
            ],
            objectives: vec![ObjectiveDef {
                col: 0,
                row: 0,
                name: "HQ".to_string(),
                owner: "p".to_string(),
                is_victory_hex: true,
                is_deploy_hex: true,
                prestige_bonus: 50,
            }],
            units: Vec::new(),
            reinforcements: Vec::new(),
        };

        let camp = LoadedCampaign {
            dir: PathBuf::from("."),
            meta: CampaignMeta {
                id: "test_tr".to_string(),
                name: "Test Transport".to_string(),
                era: "Modern".to_string(),
                years: "1941".to_string(),
                description: String::new(),
                theme: crate::data::CampaignTheme::Land,
                player_faction: FactionInfo {
                    id: "p".to_string(),
                    name: "Player".to_string(),
                    short: "PLR".to_string(),
                    color: "blue".to_string(),
                },
                enemy_faction: FactionInfo {
                    id: "e".to_string(),
                    name: "Enemy".to_string(),
                    short: "ENM".to_string(),
                    color: "red".to_string(),
                },
                scenarios: vec!["tr_test".to_string()],
            },
            unit_types,
            unit_list,
            scenarios: vec![scenario],
        };

        let mut gs = GameState::new_with_core(camp, 0, None, Some(500));
        gs.fow_enabled = false;
        gs.deployment_phase = false;

        let push_u = |gs: &mut GameState,
                      type_id: &str,
                      side: Side,
                      pos: Hex,
                      fuel: i32,
                      tr: Option<&str>|
         -> u32 {
            let id = gs.next_unit_id;
            gs.next_unit_id += 1;
            let ut = gs.unit_type(type_id).clone();
            gs.units.push(Unit {
                id,
                type_id: type_id.to_string(),
                name: type_id.to_string(),
                side,
                pos,
                strength: 10,
                ammo: ut.ammo,
                fuel,
                experience: 0,
                entrenchment: 0,
                suppressed: 0,
                has_moved: false,
                movement_left: ut.movement,
                has_attacked: false,
                is_core: false,
                transport_id: tr.map(|s| s.to_string()),
                embarked: false,
            });
            id
        };

        let inf_id = push_u(&mut gs, "p_inf", Side::Player, Hex::new(0, 0), 10, Some("p_truck"));
        let art_id = push_u(&mut gs, "p_art", Side::Player, Hex::new(0, 1), 10, Some("p_truck"));
        let tank_id = push_u(&mut gs, "p_tank", Side::Player, Hex::new(0, 2), 1, None);
        let enemy_id = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(5, 0), 0, None);

        // 1. Variant A split reachability & auto-embark
        let (foot_map, tr_only_map) = gs.reachable_split_for_unit(inf_id);
        assert!(foot_map.contains_key(&Hex::new(2, 0)), "Foot reach should include dist 2");
        assert!(!foot_map.contains_key(&Hex::new(4, 0)), "Foot reach must NOT include dist 4");
        assert!(tr_only_map.contains_key(&Hex::new(4, 0)), "Transport reach should include dist 4");

        gs.move_unit(inf_id, Hex::new(4, 0)).expect("auto-embark move to (4,0)");
        let inf = gs.unit_by_id(inf_id).unwrap();
        assert!(inf.embarked, "Moving into transport-only zone must auto-embark");
        assert!(inf.fuel < 10, "Transport movement must consume fuel");
        assert!(
            gs.attackable_targets(inf_id).is_empty(),
            "Embarked unit must not be able to attack before dismounting"
        );

        // 2. Vulnerable embarked defense vs dismounted defense
        let embarked_preview = gs.preview_combat(enemy_id, inf_id).unwrap();
        assert!(!embarked_preview.retaliates, "Unarmed truck must not retaliate");

        // 3. Manual dismount [m] restores combat ability immediately for infantry
        let now_embarked = gs.toggle_embark(inf_id).expect("dismount infantry");
        assert!(!now_embarked);
        let dismounted_preview = gs.preview_combat(enemy_id, inf_id).unwrap();
        assert!(dismounted_preview.retaliates, "Dismounted infantry retaliates normally");
        assert!(
            embarked_preview.expected_defender_loss > dismounted_preview.expected_defender_loss,
            "Embarked truck must take heavier casualties than dismounted infantry"
        );
        assert!(
            gs.attackable_targets(inf_id).contains(&enemy_id),
            "Infantry should be able to attack after dismounting"
        );

        // 4. Towed gun (Artillery) moving on transport cannot fire in the same turn even after dismounting
        gs.move_unit(art_id, Hex::new(3, 1)).expect("towed art moves on truck");
        assert!(gs.unit_by_id(art_id).unwrap().embarked);
        assert!(gs.unit_by_id(art_id).unwrap().has_attacked, "Towed gun cannot fire after transport move");
        gs.toggle_embark(art_id).expect("towed art can still dismount");
        assert!(gs.attackable_targets(art_id).is_empty());

        // 5. Ground vehicle fuel: tank with fuel = 1 moves 1 hex -> fuel = 0 -> halts, does NOT crash, refuels via [s]
        gs.move_unit(tank_id, Hex::new(1, 2)).expect("tank moves 1 hex");
        assert_eq!(gs.unit_by_id(tank_id).unwrap().fuel, 0);
        gs.end_player_turn();
        gs.end_enemy_turn();
        assert!(
            gs.unit_by_id(tank_id).is_some(),
            "Ground vehicle with 0 fuel must NOT crash on turn end"
        );
        assert!(
            gs.reachable_for_unit(tank_id).is_empty(),
            "Ground vehicle with 0 fuel cannot move"
        );
        gs.resupply_unit(tank_id).expect("tank refuels via resupply");
        assert_eq!(gs.unit_by_id(tank_id).unwrap().fuel, 6);
    }
}
