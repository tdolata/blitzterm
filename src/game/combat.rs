use super::*;

impl GameState {
    /// Returns enemy unit IDs attackable by `unit_id` from its current position.
    pub fn attackable_targets(&self, unit_id: u32) -> Vec<u32> {
        let Some(unit) = self.unit_by_id(unit_id) else {
            return Vec::new();
        };
        if unit.has_attacked || unit.ammo <= 0 || unit.strength <= 0 || unit.embarked {
            return Vec::new();
        }
        let ut = self.unit_type(&unit.type_id);
        let eff_range = ut.range + unit.hero_range_bonus();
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
                        d >= 1 && d <= eff_range.max(1)
                    } else {
                        // Ground AntiAir / Naval can engage air directly overhead (d==0) or in range
                        d <= eff_range.max(1)
                    }
                } else if att_air {
                    // Air units attack ground targets directly underneath (d==0) or adjacent (d<=range)
                    d <= eff_range.max(1)
                } else {
                    d >= 1 && d <= eff_range
                }
            })
            .map(|t| t.id)
            .collect()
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
        let att_range = att_t.range + att.hero_range_bonus();
        // Embarked defenders fight using their transport's defense, hard/soft target class, and retaliation!
        let def_t = self.unit_effective_type(def);
        let def_range = def_t.range + if def.embarked { 0 } else { def.hero_range_bonus() };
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
                if dist < 1 || dist > att_range.max(1) {
                    return None;
                }
            } else if dist > att_range.max(1) {
                return None;
            }
        } else if att_air {
            if dist > att_range.max(1) {
                return None;
            }
        } else if dist < 1 || dist > att_range {
            return None;
        }

        let def_terrain = self.terrain_at(def.pos);
        let att_terrain = self.terrain_at(att.pos);
        let attacker_aura = self.aura_bonus_for(attacker_id);
        let defender_aura = self.aura_bonus_for(defender_id);
        let att_is_engineer = !att.embarked && att_t.is_engineer;
        let def_is_engineer = !def.embarked && def_t.is_engineer;
        let engineer_assault = att_is_engineer && !att_air && !def_air && dist == 1;
        let eff_def_entrenchment = if engineer_assault { 0 } else { def_entrenchment };
        let att_terrain_bonus = if att_air {
            0
        } else if att_is_engineer && att_terrain == TerrainType::River {
            0
        } else {
            att_terrain.defense_bonus()
        };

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
                    + art.hero_attack_bonus()
                    + self.aura_bonus_for(art_id);
                let att_defense = if att_air {
                    att_t.effective_air_defense() + att.stars() + att.hero_defense_bonus() + attacker_aura
                } else {
                    let att_base = if att_terrain.is_close_terrain() {
                        att_t.close_defense
                    } else {
                        att_t.defense
                    };
                    att_base
                        + att_terrain_bonus
                        + att.entrenchment
                        + att.stars()
                        + att.hero_defense_bonus()
                        + attacker_aura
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
                def_t.air_attack > 0 && dist <= def_range.max(1)
            } else if def_air {
                dist <= def_range.max(1) && (def_t.soft_attack > 0 || def_t.hard_attack > 0)
            } else if def.embarked {
                dist <= def_range.max(1) && (def_t.soft_attack > 0 || def_t.hard_attack > 0)
            } else {
                dist <= def_range
            };

        let air_weather_penalty = if att_air && matches!(self.weather, Weather::Rain | Weather::Snow) {
            2
        } else {
            0
        };
        let eng_fort_bonus = if engineer_assault && def_t.class == UnitClass::Fortification {
            3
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
            + att.hero_attack_bonus()
            + attacker_aura
            + eng_fort_bonus
            - self.weather.attack_penalty()
            - air_weather_penalty)
        .max(1);

        let terrain_bonus = if def_air {
            0
        } else if def_is_engineer && def_terrain == TerrainType::River {
            0
        } else {
            def_terrain.defense_bonus()
        };
        let def_defense = if def_air {
            def_t.effective_air_defense() + def.stars() + def.hero_defense_bonus() + defender_aura
        } else if att_air {
            def_t.effective_air_defense() + eff_def_entrenchment + def.stars() + def.hero_defense_bonus() + defender_aura
        } else {
            let def_base = if def_terrain.is_close_terrain() {
                def_t.close_defense
            } else {
                def_t.defense
            };
            def_base
                + terrain_bonus
                + eff_def_entrenchment
                + def.stars()
                + def.hero_defense_bonus()
                + defender_aura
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
            let att_init = att_t.initiative + att.stars() + att.hero_initiative_bonus();
            let def_init = def_t.initiative
                + def.stars()
                + def.hero_initiative_bonus()
                + if !def_air && eff_def_entrenchment > 0 { 1 } else { 0 };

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
                    + def.hero_attack_bonus()
                    + defender_aura;
                let att_defense = if att_air {
                    att_t.effective_air_defense() + att.stars() + att.hero_defense_bonus() + attacker_aura
                } else if def_air {
                    att_t.effective_air_defense()
                        + att.entrenchment
                        + att.stars()
                        + att.hero_defense_bonus()
                        + attacker_aura
                } else {
                    let att_base = if att_terrain.is_close_terrain() {
                        att_t.close_defense
                    } else {
                        att_t.defense
                    };
                    att_base
                        + att_terrain_bonus
                        + att.entrenchment
                        + att.stars()
                        + att.hero_defense_bonus()
                        + attacker_aura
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

        let rugged_defense_chance = if !att_air
            && !def_air
            && dist == 1
            && eff_def_entrenchment >= 2
            && !def.embarked
            && !engineer_assault
        {
            let mut ch = (eff_def_entrenchment - 1) * 7;
            if matches!(att_t.class, UnitClass::Armor | UnitClass::Cavalry)
                && def_terrain.is_close_terrain()
            {
                ch += 12;
            } else if att_t.class.is_foot() {
                ch -= 4;
            }
            ch += (def.stars() - att.stars()).max(0) * 4;
            ch.clamp(5, 45)
        } else {
            0
        };

        let can_overrun = !att_air
            && !def_air
            && dist == 1
            && !att.has_overrun
            && matches!(att_t.class, UnitClass::Armor | UnitClass::Cavalry)
            && def_terrain != TerrainType::River
            && def_terrain.move_cost(att_t.class).is_some()
            && exp_def_loss >= def.strength;

        Some(CombatPreview {
            attacker_id,
            defender_id,
            expected_attacker_loss: (expected_support_loss + exp_retal_loss).min(att.strength),
            expected_defender_loss: exp_def_loss.min(def.strength),
            expected_support_loss,
            support_artillery_id,
            retaliates,
            terrain_bonus,
            entrenchment: eff_def_entrenchment,
            defender_trapped,
            attacker_aura,
            defender_aura,
            rugged_defense_chance,
            can_overrun,
            engineer_assault,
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

        let (att_class, att_range, att_side, att_pos, att_can_move, att_can_capture, att_is_engineer, att_had_overrun) = {
            let a = self.unit_by_id(attacker_id).ok_or("Brak atakującego")?;
            let at = self.unit_type(&a.type_id);
            (
                at.class,
                at.range,
                a.side,
                a.pos,
                at.movement > 0,
                at.can_capture && !at.is_air() && !a.embarked,
                at.is_engineer && !a.embarked,
                a.has_overrun,
            )
        };
        let (att_name, def_name, att_str, def_str, def_pos, def_class, def_cost, def_side) = {
            let a = self.unit_by_id(attacker_id).unwrap();
            let d = self.unit_by_id(defender_id).unwrap();
            let dt = self.unit_type(&d.type_id);
            (a.name.clone(), d.name.clone(), a.strength, d.strength, d.pos, dt.class, dt.cost, d.side)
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
                    art.experience = (art.experience + support_loss * 6).min(500);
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

        // 2. Classic Panzer General Rugged Defense (Twarda Obrona):
        // Entrenched defender surprises the attacker with a full-strength first strike & disrupted assault!
        let rugged_triggered = !is_ambush
            && preview.rugged_defense_chance > 0
            && preview.retaliates
            && remaining_att_str > 0
            && def_str > 0
            && ((self.next_rand() % 100) as i32) < preview.rugged_defense_chance;

        let retal_expected = (preview.expected_attacker_loss - preview.expected_support_loss).max(0);
        let (def_loss, retal_loss) = if rugged_triggered {
            // Defender fires FIRST with +1 extra punch from prepared firing positions
            let r_loss = (retal_expected + 1 + jitter_att).clamp(1, remaining_att_str);
            let surviving_att = (remaining_att_str - r_loss).max(0);
            let d_loss = if surviving_att > 0 {
                let scaled = (preview.expected_defender_loss * surviving_att * 2)
                    / (remaining_att_str.max(1) * 3);
                (scaled + jitter_def).clamp(0, def_str)
            } else {
                0
            };
            self.push_log(format!(
                "🛡 TWARDA OBRONA! {} zatrzymuje szturm {} z okopów!",
                def_name, att_name
            ));
            (d_loss, r_loss)
        } else {
            let d_loss = if remaining_att_str > 0 {
                (preview.expected_defender_loss + jitter_def).clamp(0, def_str)
            } else {
                0
            };
            let r_loss = if preview.retaliates
                && !is_ambush
                && remaining_att_str > 0
                && (def_str - d_loss) > 0
            {
                (retal_expected + jitter_att).clamp(0, remaining_att_str)
            } else {
                0
            };
            (d_loss, r_loss)
        };
        let att_loss = (support_loss + retal_loss).min(att_str);

        // Apply attacker state
        if let Some(a) = self.unit_by_id_mut(attacker_id) {
            a.strength = (a.strength - att_loss).max(0);
            a.ammo = (a.ammo - 1).max(0);
            if !is_ambush {
                a.has_attacked = true;
                // Classic Panzer General rule: attacking does NOT consume movement if the unit hasn't moved yet
                // (immobile fortifications with movement == 0 have no movement to preserve).
                if !att_can_move {
                    a.has_moved = true;
                }
            }
            a.experience = (a.experience + def_loss * 7).min(500);
        }
        if !is_ambush {
            self.last_move = None;
            self.pending_advance = None;
        }

        // Apply defender state
        if let Some(d) = self.unit_by_id_mut(defender_id) {
            d.strength = (d.strength - def_loss).max(0);
            if preview.retaliates && !is_ambush {
                d.ammo = (d.ammo - 1).max(0);
                d.experience = (d.experience + att_loss * 7).min(500);
            }
            if matches!(att_class, UnitClass::Artillery | UnitClass::Naval | UnitClass::AirBomber) {
                d.entrenchment = (d.entrenchment - 1).max(0);
                d.suppressed = (d.suppressed + 2).min(4);
            } else if att_is_engineer {
                d.entrenchment = (d.entrenchment - 2).max(0);
            } else if def_loss > 0 {
                d.entrenchment = (d.entrenchment - 1).max(0);
            }
        }

        // Retreat & Surrender in encirclement (classic Panzer General rule on close assault)
        let mut retreat_note: Option<String> = None;
        let mut did_retreat = false;
        let def_remaining = self.unit_by_id(defender_id).map(|u| u.strength).unwrap_or(0);
        let att_remaining = self.unit_by_id(attacker_id).map(|u| u.strength).unwrap_or(0);
        let is_close_assault = att_pos.distance(def_pos) == 1;
        let force_retreat = !is_ambush
            && is_close_assault
            && !att_class.is_air()
            && !def_class.is_air()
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
                did_retreat = true;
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

        // Classic Panzer General Overrun (Armor / Cavalry wipes out defender -> auto-advance & bonus attack, max 1/turn)
        let mut did_overrun = false;
        if !is_ambush
            && is_close_assault
            && !att_destroyed
            && def_destroyed
            && !att_had_overrun
            && att_remaining >= 4
            && matches!(att_class, UnitClass::Armor | UnitClass::Cavalry)
            && self.terrain_at(def_pos) != TerrainType::River
            && self.terrain_at(def_pos).move_cost(att_class).is_some()
            && self.unit_at_exact_layer(def_pos, false).is_none()
        {
            if let Some(a) = self.unit_by_id_mut(attacker_id) {
                a.pos = def_pos;
                a.entrenchment = 0;
                a.has_overrun = true;
                a.has_attacked = false;
            }
            if att_can_capture {
                self.capture_objective_at(att_side, &att_name, def_pos);
            }
            self.pending_advance = None;
            did_overrun = true;
            self.push_log(format!(
                "⚡ PRZEŁAMANIE! {} rozbija {}, zajmuje pole i może zaatakować ponownie!",
                att_name, def_name
            ));
        }

        // Classic Panzer General Advance After Combat:
        // Close-combat ground units (range == 1, non-artillery/non-AA/non-fort/non-naval/non-air)
        // that force the defender out of `def_pos` (retreat or destruction without Overrun)
        // consume their remaining normal movement and get ONLY an optional 1-hex advance into `def_pos`.
        let is_close_combat_ground = !matches!(
            att_class,
            UnitClass::Artillery
                | UnitClass::AntiAir
                | UnitClass::Fortification
                | UnitClass::Naval
                | UnitClass::AirFighter
                | UnitClass::AirBomber
        );
        let def_vacated = did_retreat || def_destroyed;
        if !did_overrun
            && !is_ambush
            && is_close_assault
            && att_range == 1
            && !att_destroyed
            && is_close_combat_ground
            && def_vacated
        {
            let can_enter_vacated = self.terrain_at(def_pos).move_cost(att_class).is_some()
                && self.unit_at_exact_layer(def_pos, false).is_none();
            let mut offer_advance = false;
            if let Some(a) = self.unit_by_id_mut(attacker_id) {
                if a.strength > 0 {
                    a.has_moved = true;
                    a.movement_left = 0;
                    offer_advance = can_enter_vacated;
                }
            }
            if offer_advance {
                self.pending_advance = Some((attacker_id, def_pos));
            }
        }

        // Field Heroes / Battle Honors (Odznaczenia / Bohaterowie Polowi) for surviving veteran player units
        if !is_ambush {
            if att_side == Side::Player && !att_destroyed && (def_loss >= 4 || def_destroyed) {
                self.try_award_hero(attacker_id, def_destroyed);
            }
            if def_side == Side::Player && !def_destroyed && (att_loss >= 4 || att_destroyed) {
                self.try_award_hero(defender_id, att_destroyed);
            }
        }

        self.recompute_visibility();
        self.check_outcome();
        Ok((att_loss, def_loss))
    }

    /// Attempts to award a Field Hero / Battle Honor to a surviving veteran player unit (max 3 per unit).
    pub fn try_award_hero(&mut self, unit_id: u32, destroyed_enemy: bool) -> Option<HeroKind> {
        let (xp, cur_heroes, unit_name, movement, range) = {
            let u = self.unit_by_id(unit_id)?;
            if u.side != Side::Player || u.strength <= 0 || u.heroes.len() >= 3 {
                return None;
            }
            let ut = self.unit_type(&u.type_id);
            (u.experience, u.heroes.clone(), u.name.clone(), ut.movement, ut.range)
        };
        let req_xp = match cur_heroes.len() {
            0 => 150,
            1 => 300,
            _ => 450,
        };
        if xp < req_xp {
            return None;
        }
        let chance = if destroyed_enemy { 15 } else { 6 };
        if (self.next_rand() % 100) as i32 >= chance {
            return None;
        }

        let mut pool = vec![
            HeroKind::Attack,
            HeroKind::Defense,
            HeroKind::Initiative,
            HeroKind::Spotting,
        ];
        if movement > 0 {
            pool.push(HeroKind::Movement);
        }
        if range >= 2 {
            pool.push(HeroKind::Range);
        }
        // Prefer distinct heroes that this unit does not yet possess
        let fresh: Vec<HeroKind> = pool
            .iter()
            .copied()
            .filter(|h| !cur_heroes.contains(h))
            .collect();
        let choices = if fresh.is_empty() { &pool } else { &fresh };
        let chosen = choices[(self.next_rand() as usize) % choices.len()];

        if let Some(u) = self.unit_by_id_mut(unit_id) {
            u.heroes.push(chosen);
            if chosen == HeroKind::Movement && !u.has_moved {
                u.movement_left += 1;
            }
        }
        self.push_log(format!(
            "🏅 ODZNACZENIE! {} zdobywa cechę: {}!",
            unit_name,
            chosen.label()
        ));
        Some(chosen)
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

