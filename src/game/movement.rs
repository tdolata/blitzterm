use super::*;

impl GameState {
    /// Toggles embarked state (`[m]` Mount / Dismount) for a unit with an organic transport.
    /// Returns `Ok(true)` if now embarked, `Ok(false)` if now dismounted.
    pub fn toggle_embark(&mut self, unit_id: u32) -> Result<bool, String> {
        let (pos, side, currently_embarked, has_moved, has_attacked, name, tr_opt, can_capture, is_towed) = {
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
                ut.is_towed_gun(),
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
            if has_moved {
                return Err("Nie można załadować jednostki do transportu po wykonaniu ruchu.".to_string());
            }
            if has_attacked && is_towed {
                return Err("Działo holowane po oddaniu strzału nie może wsiąść do transportu w tej turze.".to_string());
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
        let respect_fow = unit.side == Side::Player && self.fow_enabled;
        self.compute_reachable_core(unit, class, budget, is_air, is_armored_tr, respect_fow)
    }

    /// Ground reachability that knows every enemy (forced retreats are resolved by the engine,
    /// not by what the retreating side can see).
    pub(crate) fn compute_reachable_unfogged(&self, unit: &Unit, class: UnitClass, budget: i32, is_armored_tr: bool) -> HashMap<Hex, i32> {
        self.compute_reachable_core(unit, class, budget, false, is_armored_tr, false)
    }

    fn compute_reachable_core(
        &self,
        unit: &Unit,
        class: UnitClass,
        budget: i32,
        is_air: bool,
        is_armored_tr: bool,
        respect_fow: bool,
    ) -> HashMap<Hex, i32> {
        if budget <= 0 {
            return HashMap::new();
        }
        let side = unit.side;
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

        // Friendly dismounted Engineers standing on a River hex act as a pontoon bridge!
        let friendly_engineer_rivers: HashSet<Hex> = if is_air {
            HashSet::new()
        } else {
            self.units
                .iter()
                .filter(|u| {
                    u.side == side
                        && u.strength > 0
                        && u.id != unit.id
                        && !u.embarked
                        && self.unit_type(&u.type_id).is_engineer
                        && self.terrain_at(u.pos) == TerrainType::River
                })
                .map(|u| u.pos)
                .collect()
        };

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
                if class != UnitClass::Naval && friendly_engineer_rivers.contains(&h) {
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
                    (class != UnitClass::Naval
                        && self.terrain_at(h) == TerrainType::River
                        && !friendly_engineer_rivers.contains(&h))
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
        if unit.strength <= 0 {
            return (HashMap::new(), HashMap::new());
        }
        let ut = self.unit_type(&unit.type_id);
        let is_air = ut.is_air();

        // A land unit never advances onto water (that takes a port and sea transport).
        let advance_ok = |h: Hex| is_air || ut.class == UnitClass::Naval || self.terrain_at(h) != TerrainType::Water;
        if unit.has_moved {
            // Optional free 1-hex Advance After Combat into the hex just vacated by the defender
            if let Some((adv_id, adv_hex)) = self.pending_advance {
                if adv_id == unit_id && advance_ok(adv_hex) && self.unit_at_exact_layer(adv_hex, is_air).is_none() {
                    let mut one = HashMap::new();
                    one.insert(adv_hex, 0);
                    return (one, HashMap::new());
                }
            }
            return (HashMap::new(), HashMap::new());
        }

        // At sea: sail on over water, or land on any shore hex next to the course (landing ends
        // the move).
        if self.unit_at_sea(unit) {
            let respect_fow = unit.side == Side::Player && self.fow_enabled;
            let mut out: HashMap<Hex, i32> = self
                .compute_reachable_core(unit, UnitClass::Naval, SEA_TRANSPORT_MOVE, false, false, respect_fow)
                .into_iter()
                .filter(|&(h, _)| h != unit.pos && self.terrain_at(h) == TerrainType::Water)
                .collect();
            let mut course: Vec<Hex> = out.keys().copied().collect();
            course.push(unit.pos);
            course.sort_by_key(|h| (h.row, h.col));
            for h in course {
                for n in h.neighbors() {
                    let t = self.terrain_at(n);
                    if !self.in_bounds(n)
                        || t == TerrainType::Water
                        || t.move_cost(ut.class).is_none()
                        || !self.is_landing_site(n, unit.side)
                    {
                        continue;
                    }
                    let blocked = self
                        .unit_at_exact_layer(n, false)
                        .is_some_and(|o| o.side == unit.side || !respect_fow || self.visible_hexes.contains(&n));
                    if !blocked {
                        out.entry(n).or_insert(SEA_TRANSPORT_MOVE);
                    }
                }
            }
            return (out, HashMap::new());
        }

        let hero_mov = unit.hero_movement_bonus();
        if unit.embarked {
            if let Some(tr) = self.unit_transport_type(unit) {
                let mut budget = tr.movement + hero_mov;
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

        // Movement spent retreating since the unit's last turn is missing from this one.
        let base_mov = if ut.movement > 0 { (ut.movement + hero_mov - unit.retreat_spent).max(0) } else { 0 };
        let mut budget = if ut.has_recon_move() && unit.movement_left > 0 {
            unit.movement_left.min(base_mov)
        } else {
            base_mov
        };
        if is_air && matches!(self.weather, Weather::Rain | Weather::Snow) {
            budget = (budget - 2).max(1);
        }
        if ut.fuel > 0 {
            budget = budget.min(unit.fuel);
        }
        let mut normal = self.compute_reachable_with_profile(unit, ut.class, budget, is_air, false);
        // Optional advance into the hex the defender just left: offered on top of the unit's own
        // movement, which it gives up if it takes the hex.
        if let Some((adv_id, adv_hex)) = self.pending_advance {
            if adv_id == unit_id && advance_ok(adv_hex) && self.unit_at_exact_layer(adv_hex, is_air).is_none() {
                normal.insert(adv_hex, 0);
            }
        }
        // In a port: sea transport takes the unit out onto the water (ending its move).
        if self.can_embark_at_sea(unit) {
            let respect_fow = unit.side == Side::Player && self.fow_enabled;
            for (h, c) in self.compute_reachable_core(unit, UnitClass::Naval, SEA_TRANSPORT_MOVE, false, false, respect_fow) {
                if h != unit.pos && self.terrain_at(h) == TerrainType::Water {
                    normal.entry(h).or_insert(c);
                }
            }
        }

        // If dismounted and owns an organic transport, compute extended transport-only reachability
        // (Panzer General rule: towed Artillery/AntiAir cannot embark into transport after firing in the same turn)
        let mut transport_only = HashMap::new();
        let towed_fired = unit.has_attacked && ut.is_towed_gun();
        if !is_air
            && !unit.embarked
            && !towed_fired
            && self.terrain_at(unit.pos).move_cost(UnitClass::Transport).is_some()
        {
            if let Some(tr) = self.unit_transport_type(unit) {
                let mut tr_budget = tr.movement + hero_mov;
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

    /// Returns `(can_move, can_attack)` action availability flags for a unit in the current turn.
    /// Note: optional `pending_advance` is NOT a new movement action and does not light up the Move LED.
    pub fn unit_action_flags(&self, unit: &Unit) -> (bool, bool) {
        if unit.strength <= 0 {
            return (false, false);
        }
        let ut = self.unit_type(&unit.type_id);
        let can_move = ut.movement > 0 && !unit.has_moved;
        let can_attack = !unit.has_attacked
            && unit.ammo > 0
            && !unit.embarked
            && (can_move || !self.attackable_targets(unit.id).is_empty());
        (can_move, can_attack)
    }

    /// Returns true if the unit still has at least one meaningful action this turn
    /// (can move / advance, OR still has an attackable enemy in range).
    pub fn unit_can_act(&self, unit: &Unit) -> bool {
        let (can_move, can_attack) = self.unit_action_flags(unit);
        can_move || can_attack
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
        let is_pending_advance = self.pending_advance == Some((unit_id, dest));
        let (normal_map, tr_only_map) = self.reachable_split_for_unit(unit_id);
        let (move_cost, auto_embark) = if let Some(&c) = normal_map.get(&dest) {
            (c, false)
        } else if let Some(&c) = tr_only_map.get(&dest) {
            (c, true)
        } else {
            return Err("Cel poza zasięgiem ruchu.".to_string());
        };
        self.pending_advance = None;

        let is_air = self
            .unit_by_id(unit_id)
            .map(|u| self.unit_is_air(u))
            .unwrap_or(false);

        // Check for ambush (hidden enemy on destination in the same layer) — CANNOT be undone!
        if let Some(enemy) = self.unit_at_exact_layer(dest, is_air).cloned() {
            if let Some(unit) = self.unit_by_id(unit_id).cloned() {
                if enemy.side != unit.side {
                    self.last_move = None;
                    // Stop on the last hex along the line from unit.pos to dest that the unit could
                    // actually have reached (never teleport onto impassable terrain or past blockers).
                    let line = unit.pos.line_to(dest);
                    let stop_hex = line
                        .iter()
                        .rev()
                        .skip(1)
                        .find(|&&h| {
                            h == unit.pos
                                || ((normal_map.contains_key(&h) || tr_only_map.contains_key(&h))
                                    && self.unit_at_exact_layer(h, is_air).is_none())
                        })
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
            let max_mov = if ut.movement > 0 { ut.movement + u.hero_movement_bonus() } else { 0 };
            let cur_left = if u.movement_left > 0 { u.movement_left } else { max_mov };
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
                max_mov,
                u.fuel,
                u.embarked,
                moving_embarked,
                uses_fuel,
                ut.is_towed_gun(),
            )
        };
        // Embarking onto sea transport, sailing or landing: the move ends the unit's turn, burns
        // none of its own fuel and leaves no attack (a landing assaults next turn).
        let sea_leg = {
            let u = self.unit_by_id(unit_id).ok_or("Nie znaleziono jednostki")?;
            let ut = self.unit_type(&u.type_id);
            !ut.is_air()
                && ut.class != UnitClass::Naval
                && (self.terrain_at(dest) == TerrainType::Water || self.terrain_at(u.pos) == TerrainType::Water)
        };
        let uses_fuel = uses_fuel && !sea_leg;
        let has_recon = has_recon && !sea_leg;
        let prev_objective = self.objectives.get(&dest).cloned();
        let prev_player_prestige = self.player_prestige;
        // Enemy units the player could already see before this move (Fog of War):
        // a move that reveals new enemies gave the player information, so it cannot be undone.
        let seen_enemies_before: HashSet<u32> = self.visible_enemy_ids();

        // Recon Move (Skirmishers & light recon cavalry): can move in multiple hops per turn until movement_left == 0 or entering ZoC/River
        let entered_zoc = dest.neighbors().iter().any(|&nb| {
            self.unit_at_exact_layer(nb, is_air)
                .map(|other| other.side != side)
                .unwrap_or(false)
        });
        let entered_river = !is_air && self.terrain_at(dest) == TerrainType::River;
        let new_mov_left = (prev_mov_left - move_cost).max(0);
        let can_continue_recon = !is_pending_advance
            && has_recon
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
            if sea_leg {
                u.has_attacked = true;
            }
        }
        if sea_leg {
            let landing = self.terrain_at(dest) != TerrainType::Water;
            let note = if landing {
                format!("⚓ {} ląduje na brzegu.", unit_name)
            } else if self.terrain_at(from_pos) != TerrainType::Water {
                format!("⚓ {} zaokrętowuje się na transport morski.", unit_name)
            } else {
                String::new()
            };
            if !note.is_empty() {
                self.push_log(note);
            }
        }

        // Overrun: a fast unit that destroyed the defender and takes its hex may attack again.
        if is_pending_advance && self.pending_overrun == Some((unit_id, dest)) {
            if let Some(u) = self.unit_by_id_mut(unit_id) {
                u.has_attacked = false;
                u.has_overrun = true;
            }
            self.push_log(format!("⚡ PRZEŁAMANIE! {} zajmuje pole i może zaatakować ponownie.", unit_name));
        }
        self.pending_overrun = None;

        // Capture objective if applicable
        if can_capture {
            self.capture_objective_at(side, &unit_name, dest);
        }

        self.recompute_visibility();
        self.check_outcome();

        let revealed_enemies = side == Side::Player
            && self
                .visible_enemy_ids()
                .iter()
                .any(|id| !seen_enemies_before.contains(id));
        if revealed_enemies {
            self.push_log(format!(
                "👀 {} wykrywa wroga — tego ruchu nie można cofnąć.",
                unit_name
            ));
        }

        if side == Side::Player
            && self.outcome == ScenarioOutcome::Ongoing
            && !is_pending_advance
            && !revealed_enemies
        {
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

    /// IDs of living Enemy units currently visible to the player (all of them when Fog of War is off).
    fn visible_enemy_ids(&self) -> HashSet<u32> {
        self.units
            .iter()
            .filter(|u| u.side == Side::Enemy && u.strength > 0 && self.is_visible_to_player(u.pos))
            .map(|u| u.id)
            .collect()
    }

    pub(super) fn capture_objective_at(&mut self, side: Side, unit_name: &str, dest: Hex) {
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

}
