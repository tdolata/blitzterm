use super::*;

impl GameState {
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
        if self.unit_by_id(unit_id).is_some_and(|u| self.unit_at_sea(u)) {
            return Err("Oddział na morzu nie przyjmuje uzupełnień.".to_string());
        }
        let (side, has_acted, max_ammo, max_fuel, cur_str, name, is_air, can_air_sup) = {
            let u = self.unit_by_id(unit_id).ok_or("Brak jednostki")?;
            let ut = self.unit_type(&u.type_id);
            (
                u.side,
                u.has_moved || u.has_attacked,
                ut.ammo,
                self.unit_max_fuel(u),
                u.strength,
                u.name.clone(),
                ut.is_air(),
                self.can_air_resupply(u),
            )
        };
        if has_acted {
            return Err("Jednostka już działała w tej turze.".to_string());
        }
        // Aircraft can only be rebuilt over a friendly Airfield (or Carrier, if carrier-capable),
        // exactly like ammo/fuel resupply — not in mid-air over enemy territory.
        if is_air && !can_air_sup {
            return Err(
                "Samolot można uzupełnić wyłącznie nad własnym Lotniskiem (lub Lotniskowcem, jeśli pokładowy)!"
                    .to_string(),
            );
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
        if self.unit_by_id(unit_id).is_some_and(|u| self.unit_at_sea(u)) {
            return Err("Oddział na morzu nie pobiera zaopatrzenia.".to_string());
        }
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

    /// Returns empty friendly deployment hexes for `side`, in map order (top row first), so the
    /// choice of a mobilisation point never depends on hash-map iteration order.
    pub fn available_deploy_hexes(&self, side: Side) -> Vec<Hex> {
        let mut hexes: Vec<Hex> = self
            .objectives
            .values()
            .filter(|o| o.owner == Some(side) && o.is_deploy_hex)
            .map(|o| o.pos)
            .filter(|&pos| self.unit_at(pos).is_none())
            .collect();
        hexes.sort_by_key(|h| (h.row, h.col));
        hexes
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
            heroes: Vec::new(),
            has_overrun: false,
                retreat_spent: 0,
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
                heroes: u.heroes.clone(),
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
        let keeps_transport = to.can_have_transport();
        if let Some(u) = self.unit_by_id_mut(unit_id) {
            u.type_id = to.id.clone();
            u.ammo = to.ammo;
            u.has_moved = true;
            u.has_attacked = true;
            // A class that cannot use organic transport (e.g. infantry -> armor) loses its trucks.
            if !keeps_transport {
                u.transport_id = None;
                u.embarked = false;
            }
        }
        // Re-base fuel on the new type's capacity (otherwise fuel from the old type leaks over).
        let new_max_fuel = self.unit_by_id(unit_id).map(|u| self.unit_max_fuel(u)).unwrap_or(0);
        if let Some(u) = self.unit_by_id_mut(unit_id) {
            u.fuel = new_max_fuel;
        }
        self.push_log(format!(
            "{} ulepszono do {} (-{} prestiżu)!",
            name, to.name, cost
        ));
        self.recompute_visibility();
        Ok(())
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

    /// Whether an enemy ground unit stands next to `u`. Units in contact cannot improve their
    /// positions: entrenchment is built before the fight or behind the lines, not under fire.
    fn in_contact(&self, u: &Unit) -> bool {
        u.pos.neighbors().iter().any(|&n| {
            self.unit_at_ground(n).is_some_and(|e| e.side != u.side && e.strength > 0)
        })
    }

    /// A side's own turn is over: movement lost to retreats before it has been paid.
    fn clear_retreat_spent(&mut self, side: Side) {
        for u in self.units.iter_mut().filter(|u| u.side == side) {
            u.retreat_spent = 0;
        }
    }

    pub fn end_player_turn(&mut self) {
        self.last_move = None;
        self.pending_advance = None;
        self.pending_overrun = None;
        self.clear_retreat_spent(Side::Player);
        self.process_turn_end_fuel(Side::Player);
        // Dig in ground units that didn't move and are not in contact with the enemy
        let terrain_caps: Vec<(u32, i32)> = self
            .units
            .iter()
            .filter(|u| u.side == Side::Player && !u.has_moved && !self.unit_is_air(u) && !self.in_contact(u) && !self.unit_at_sea(u))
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
                u.has_overrun = false;
                u.suppressed = 0;
                u.movement_left = if mov > 0 { (mov + u.hero_movement_bonus() - u.retreat_spent).max(0) } else { 0 };
            }
        }
        self.enemy_prestige += self.enemy_income();
    }

    pub fn end_enemy_turn(&mut self) {
        self.pending_advance = None;
        self.pending_overrun = None;
        self.clear_retreat_spent(Side::Enemy);
        self.process_turn_end_fuel(Side::Enemy);
        // Dig in enemy ground units that didn't move
        let terrain_caps: Vec<(u32, i32)> = self
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy && !u.has_moved && !self.unit_is_air(u) && !self.in_contact(u) && !self.unit_at_sea(u))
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
                u.has_overrun = false;
                u.suppressed = 0;
                u.movement_left = if mov > 0 { (mov + u.hero_movement_bonus() - u.retreat_spent).max(0) } else { 0 };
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
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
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

}
