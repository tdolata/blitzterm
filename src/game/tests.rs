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
            heroes: Vec::new(),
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

    /// One battle of a simulated campaign.
    struct SimBattle {
        name: String,
        outcome: ScenarioOutcome,
        turn: u32,
        max_turns: u32,
        major_turns: u32,
        objectives: (usize, usize),
        core: usize,
        avg_stars: f64,
        heroes: usize,
        prestige: i32,
        hq: Vec<String>,
        /// Attempts it took (a lost battle is replayed, as in the game).
        attempts: u32,
    }

    /// Who commands the player's side in a simulated campaign.
    #[derive(Clone, Copy)]
    enum SimPlayer {
        /// The simple test bot (`play_tactical_player_turn`).
        Bot,
        /// One of the game's AIs.
        Ai(crate::ai::AiKind),
    }

    /// Plays a whole campaign the way the game does (battle by battle, core army carried over,
    /// prestige and victory bonus), with a simulated HQ between battles: replacements (elite for
    /// veterans), recruiting back to 8 core units, upgrades and veteran overstrength.
    fn simulate_campaign(camp: &LoadedCampaign, player: SimPlayer, enemy: crate::ai::AiKind, fog: bool) -> (Vec<SimBattle>, bool) {
        simulate_campaign_with(camp, player, enemy, fog, &crate::ai::llm::LlmConfig::default(), 1)
    }

    /// Simulation settings beyond the players: difficulty and a seed offset (another roll of
    /// the dice for the whole campaign).
    #[derive(Clone, Copy, Default)]
    struct SimSetup {
        difficulty: crate::game::Difficulty,
        seed: u64,
    }

    thread_local! {
        static SIM_SETUP: std::cell::Cell<SimSetup> = std::cell::Cell::new(SimSetup::default());
    }

    fn simulate_campaign_with(
        camp: &LoadedCampaign,
        player: SimPlayer,
        enemy: crate::ai::AiKind,
        fog: bool,
        cfg: &crate::ai::llm::LlmConfig,
        attempts: u32,
    ) -> (Vec<SimBattle>, bool) {
        let mut sc_idx = 0usize;
        let mut prestige = camp.scenarios[0].player_prestige;
        let mut core_army: Vec<CoreUnit> = Vec::new();
        let mut battles = Vec::new();
        loop {
            // A lost battle is replayed from the same starting point (another roll of the dice).
            let mut attempt = 0u32;
            let st = loop {
            let core_opt = if core_army.is_empty() { None } else { Some(core_army.as_slice()) };
            let mut st = GameState::new_with_core(camp.clone(), sc_idx, core_opt, Some(prestige));
            let setup = SIM_SETUP.with(|c| c.get());
            st.rng_state = st
                .rng_state
                .wrapping_add((attempt as u64 + setup.seed * 101).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            st.apply_difficulty(setup.difficulty);
            attempt += 1;
            st.fow_enabled = fog;
            st.recompute_visibility();
            cfg.forget();
            st.enter_deployment_phase();
            st.finish_deployment();
            while st.outcome == ScenarioOutcome::Ongoing && st.turn <= st.max_turns + 1 {
                match player {
                    SimPlayer::Bot => play_tactical_player_turn(&mut st),
                    SimPlayer::Ai(kind) => {
                        crate::ai::run_side_turn(&mut st, Side::Player, kind, cfg);
                    }
                }
                if st.outcome == ScenarioOutcome::Ongoing {
                    st.end_player_turn();
                    crate::ai::run_side_turn(&mut st, Side::Enemy, enemy, cfg);
                    st.end_enemy_turn();
                }
            }
            if st.outcome != ScenarioOutcome::Defeat || attempt >= attempts {
                break st;
            }
            };

            let survivors = st.extract_core_army();
            let bonus = match st.outcome {
                ScenarioOutcome::MajorVictory => 150,
                ScenarioOutcome::MinorVictory => 80,
                _ => 0,
            };
            prestige = st.player_prestige + bonus;
            let mut battle = SimBattle {
                name: st.scenario.name.clone(),
                outcome: st.outcome,
                turn: st.turn.min(st.max_turns),
                max_turns: st.max_turns,
                major_turns: st.major_victory_turns,
                objectives: st.victory_hex_counts(),
                core: survivors.len(),
                avg_stars: if survivors.is_empty() {
                    0.0
                } else {
                    survivors.iter().map(|c| c.stars() as f64).sum::<f64>() / survivors.len() as f64
                },
                heroes: survivors.iter().map(|u| u.heroes.len()).sum(),
                prestige,
                hq: Vec::new(),
                attempts: attempt,
            };
            let won = matches!(st.outcome, ScenarioOutcome::MajorVictory | ScenarioOutcome::MinorVictory);
            let next = if won { st.next_scenario_index() } else { None };
            if let Some(next_idx) = next {
                core_army = survivors;
                battle.hq = simulate_hq(camp, &mut core_army, &mut prestige, camp.scenarios[next_idx].year());
                battle.prestige = prestige;
                battles.push(battle);
                sc_idx = next_idx;
            } else {
                battles.push(battle);
                return (battles, won);
            }
        }
    }

    /// The HQ between battles in a simulated campaign; returns what it did.
    /// The simulated player's work in the Campaign HQ between battles (`year`: of the next
    /// battle), as a sensible commander would do it:
    /// 1. replacements for worn units (elite ones for veterans);
    /// 2. upgrades to the newest available type along each unit's upgrade line;
    /// 3. the core rebuilt to at least 8 units, a quarter of it artillery (assaults on dug-in
    ///    positions need it), the rest the best available infantry;
    /// 4. overstrength for veterans with prestige to spare.
    fn simulate_hq(camp: &LoadedCampaign, core_army: &mut Vec<CoreUnit>, prestige: &mut i32, year: Option<i32>) -> Vec<String> {
        let mut hq_actions = Vec::new();
        let fid = camp.meta.player_faction.id.clone();
        // A fleet campaign (most of the core at sea) rebuilds with warships.
        let naval_core = {
            let ships = core_army
                .iter()
                .filter(|c| camp.unit_types.get(&c.type_id).is_some_and(|t| t.class == UnitClass::Naval))
                .count();
            ships * 2 > core_army.len()
        };
        let usable = |t: &UnitType| {
            (t.faction == fid || t.faction == "any")
                && t.cost > 0
                && !t.is_transport()
                && !t.is_air()
                && t.class != UnitClass::Fortification
                && (t.class == UnitClass::Naval) == naval_core
                && t.is_available_in_year(year)
        };
        // 1. Replacements.
        for cu in core_army.iter_mut() {
            if cu.strength < 10 {
                let ut_cost = camp.unit_types.get(&cu.type_id).map(|u| u.cost).unwrap_or(100);
                let missing = 10 - cu.strength;
                let elite = cu.stars() >= 1;
                let base = ((ut_cost * missing) as f64 / 10.0).ceil() as i32;
                let cost = if elite { (base * 3) / 2 } else { base }.max(10);
                if *prestige >= cost {
                    *prestige -= cost;
                    if !elite {
                        cu.experience = (cu.experience * cu.strength) / 10;
                    }
                    cu.strength = 10;
                }
            }
        }
        // 2. Upgrades: the newest available type the unit's upgrade line reaches.
        for cu in core_army.iter_mut() {
            let Some(from) = camp.unit_types.get(&cu.type_id).cloned() else { continue };
            let mut line: Vec<&UnitType> = Vec::new();
            let mut frontier: Vec<String> = from.upgrades_to.clone();
            let mut seen = std::collections::HashSet::new();
            while let Some(id) = frontier.pop() {
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(t) = camp.unit_types.get(&id) {
                    if t.is_available_in_year(year) {
                        line.push(t);
                    }
                    frontier.extend(t.upgrades_to.iter().cloned());
                }
            }
            line.sort_by_key(|t| (std::cmp::Reverse(t.cost), t.id.clone()));
            if let Some(to) = line.into_iter().find(|t| *prestige >= upgrade_cost(&from, t) + 80) {
                *prestige -= upgrade_cost(&from, to);
                cu.type_id = to.id.clone();
                hq_actions.push(format!("Ulepszono→{}", to.short));
            }
        }
        // 3. Rebuild with artillery support.
        let best_of = |class: UnitClass, budget: i32| {
            camp.unit_list
                .iter()
                .filter(|t| usable(t) && t.class == class && t.cost <= budget)
                .max_by_key(|t| (t.cost, std::cmp::Reverse(t.id.clone())))
                .cloned()
        };
        let is_artillery = |cu: &CoreUnit| camp.unit_types.get(&cu.type_id).is_some_and(|t| t.class == UnitClass::Artillery);
        while core_army.len() < 8 {
            let guns = core_army.iter().filter(|c| is_artillery(c)).count();
            let pick = if naval_core {
                best_of(UnitClass::Naval, *prestige)
            } else if guns * 4 < core_army.len() + 1 {
                best_of(UnitClass::Artillery, *prestige)
            } else {
                None
            }
            .or_else(|| best_of(UnitClass::Infantry, *prestige));
            let Some(t) = pick else { break };
            *prestige -= t.cost;
            core_army.push(CoreUnit {
                type_id: t.id.clone(),
                name: format!("Nowy {}", t.name),
                strength: 10,
                experience: 0,
                transport_id: None,
                heroes: Vec::new(),
            });
            hq_actions.push(format!("Werbunek:{}", t.short));
        }
        // 4. Overstrength for veterans.
        for cu in core_army.iter_mut() {
            if cu.strength >= 10 && cu.strength < cu.max_overstrength().min(13) {
                if let Some(ut) = camp.unit_types.get(&cu.type_id) {
                    let cost = overstrength_step_cost(ut);
                    if *prestige >= cost + 120 {
                        *prestige -= cost;
                        cu.strength += 1;
                        hq_actions.push(format!("OS:{}/{}", cu.strength, cu.max_overstrength()));
                    }
                }
            }
        }
        hq_actions
    }

    fn print_campaign(camp: &LoadedCampaign, battles: &[SimBattle], completed: bool) {
        for (i, b) in battles.iter().enumerate() {
            println!(
                "  Bitwa #{}: {:<34} | {:<12?} | Tura {:>2}/{:<2} (wielkie do {:<2}) | Cele {}/{} | Rdzeń: {:>2} (śr. {:.1}★, 🏅 {}) | P:{}",
                i + 1,
                b.name,
                b.outcome,
                b.turn,
                b.max_turns,
                b.major_turns,
                b.objectives.0,
                b.objectives.1,
                b.core,
                b.avg_stars,
                b.heroes,
                b.prestige
            );
            if b.attempts > 1 {
                println!("      (podejście {})", b.attempts);
            }
            if !b.hq.is_empty() {
                println!("      [Sztab] {}", b.hq.join(", "));
            }
        }
        if completed {
            println!("  >>> UKOŃCZONO CAŁĄ KAMPANIĘ ({} bitew)", battles.len());
        } else if let Some(last) = battles.last() {
            println!(
                "  >>> KAMPANIA ZATRZYMANA NA BITWIE {} z {}: {}",
                battles.len(),
                camp.scenarios.len(),
                last.name
            );
        }
    }

    #[test]
    #[ignore]
    fn playtest_full_campaigns() {
        for camp in load_all_campaigns(Path::new("campaigns")).unwrap() {
            println!("\n============================================================");
            println!("  SYMULACJA PEŁNEJ KAMPANII: {} ({})", camp.meta.name, camp.meta.years);
            println!("============================================================");
            let (battles, completed) = simulate_campaign(&camp, SimPlayer::Bot, crate::ai::AiKind::default(), false);
            print_campaign(&camp, &battles, completed);
        }
    }

    /// What happened over a battle, for the balance diagnosis.
    #[derive(Default)]
    struct BattleTrace {
        /// Strength each side lost (every unit that took part, reinforcements included).
        player_lost: i32,
        enemy_lost: i32,
        /// Strength that took part on each side (largest strength each unit had).
        player_total: i32,
        enemy_total: i32,
        /// Most victory objectives the player held at once, and the turn it first held any.
        best_held: usize,
        first_capture: Option<u32>,
    }

    /// Plays a prepared battle to its end with the given AIs, tracing losses and objectives.
    fn play_battle(st: &mut GameState, player: crate::ai::AiKind, enemy: crate::ai::AiKind) -> BattleTrace {
        let cfg = crate::ai::llm::LlmConfig::default();
        let mut peak: HashMap<u32, (Side, i32)> = HashMap::new();
        let mut trace = BattleTrace::default();
        let mut observe = |st: &GameState, trace: &mut BattleTrace| {
            for u in &st.units {
                let e = peak.entry(u.id).or_insert((u.side, 0));
                e.1 = e.1.max(u.strength);
            }
            let (own, _) = st.victory_hex_counts();
            trace.best_held = trace.best_held.max(own);
            if own > 0 && trace.first_capture.is_none() {
                trace.first_capture = Some(st.turn);
            }
        };
        observe(st, &mut trace);
        while st.outcome == ScenarioOutcome::Ongoing && st.turn <= st.max_turns + 1 {
            crate::ai::run_side_turn(st, Side::Player, player, &cfg);
            observe(st, &mut trace);
            if st.outcome == ScenarioOutcome::Ongoing {
                st.end_player_turn();
                crate::ai::run_side_turn(st, Side::Enemy, enemy, &cfg);
                st.end_enemy_turn();
                observe(st, &mut trace);
            }
        }
        for (id, (side, top)) in &peak {
            let now = st.unit_by_id(*id).map(|u| u.strength).unwrap_or(0);
            let (lost, total) = if *side == Side::Player {
                (&mut trace.player_lost, &mut trace.player_total)
            } else {
                (&mut trace.enemy_lost, &mut trace.enemy_total)
            };
            *lost += (top - now).max(0);
            *total += top;
        }
        trace
    }


    /// Balance diagnosis: walks every campaign battle by battle (a lost battle does not stop the
    /// walk), the tactical AI against the tactical AI with the fog of war on, and for each battle
    /// reports the real result and the turn the player would need without a turn limit.
    /// `cargo test --release balance_diagnostics -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn balance_diagnostics() {
        use crate::ai::AiKind::Tactical;
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        println!("kampania;bitwa;nr;wynik;tura;limit;wielkie_do;potrzebne;cele_koniec;cele_max;pierwszy_cel;straty_gr_%;straty_wr_%;rdzen;sila_gr;sila_wr");
        for camp in &campaigns {
            let mut idx = 0usize;
            let mut prestige = camp.scenarios[0].player_prestige;
            let mut core: Vec<CoreUnit> = Vec::new();
            let mut seen = std::collections::HashSet::new();
            while seen.insert(idx) {
                let start = |core: &Vec<CoreUnit>| {
                    let c = if core.is_empty() { None } else { Some(core.as_slice()) };
                    let mut st = GameState::new_with_core(camp.clone(), idx, c, Some(prestige));
                    st.fow_enabled = true;
                    st.recompute_visibility();
                    st.enter_deployment_phase();
                    st.finish_deployment();
                    st
                };
                let mut st = start(&core);
                let trace = play_battle(&mut st, Tactical, Tactical);
                // The same battle without a turn limit (twice the turns): when would it be won?
                let mut open = start(&core);
                open.max_turns *= 2;
                play_battle(&mut open, Tactical, Tactical);
                let needed = if open.outcome != ScenarioOutcome::Defeat { open.turn.to_string() } else { "-".to_string() };
                let (own, tot) = st.victory_hex_counts();
                println!(
                    "{};{};{};{:?};{};{};{};{};{}/{};{};{};{};{};{};{};{}",
                    camp.meta.id,
                    st.scenario.id,
                    idx + 1,
                    st.outcome,
                    st.turn.min(st.max_turns),
                    st.max_turns,
                    st.major_victory_turns,
                    needed,
                    own,
                    tot,
                    trace.best_held,
                    trace.first_capture.map(|t| t.to_string()).unwrap_or("-".into()),
                    100 * trace.player_lost / trace.player_total.max(1),
                    100 * trace.enemy_lost / trace.enemy_total.max(1),
                    core.len(),
                    trace.player_total,
                    trace.enemy_total
                );
                let won = st.outcome != ScenarioOutcome::Defeat;
                prestige = st.player_prestige + match st.outcome {
                    ScenarioOutcome::MajorVictory => 150,
                    ScenarioOutcome::MinorVictory => 80,
                    _ => 0,
                };
                let next = if won { st.next_scenario_index() } else if idx + 1 < camp.scenarios.len() { Some(idx + 1) } else { None };
                let Some(n) = next else { break };
                core = st.extract_core_army();
                simulate_hq(camp, &mut core, &mut prestige, camp.scenarios[n].year());
                idx = n;
            }
        }
    }

    /// Economy experiment multiplier from the environment (1.0 when unset).
    fn econ(name: &str) -> f64 {
        std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(1.0)
    }

    /// Core army a player is likely to bring to each battle of `camp` (index = scenario): the
    /// campaign walked in file order with generous turn limits (three times as long), the tactical
    /// AI on both sides, survivors carried on through the simulated HQ even after a lost battle.
    fn campaign_core_fixtures(camp: &LoadedCampaign) -> Vec<(Vec<CoreUnit>, i32)> {
        use crate::ai::AiKind::Tactical;
        let mut fixtures = Vec::new();
        let mut core: Vec<CoreUnit> = Vec::new();
        let mut prestige = camp.scenarios[0].player_prestige;
        for idx in 0..camp.scenarios.len() {
            fixtures.push((core.clone(), prestige));
            // A player who gets through the campaign replays a lost battle: up to five attempts,
            // the army of the first won attempt goes on (or of the last one, if none was won).
            let mut st = None;
            for attempt in 0..5u64 {
                let c = if core.is_empty() { None } else { Some(core.as_slice()) };
                let mut g = GameState::new_with_core(camp.clone(), idx, c, Some(prestige));
                g.rng_state = g.rng_state.wrapping_add(attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                g.fow_enabled = true;
                g.recompute_visibility();
                g.enter_deployment_phase();
                g.finish_deployment();
                g.max_turns *= 3;
                g.scenario.max_turns = g.max_turns;
                g.prestige_per_turn = (g.prestige_per_turn as f64 * econ("X_INCOME")) as i32;
                play_battle(&mut g, Tactical, Tactical);
                let won = g.outcome != ScenarioOutcome::Defeat;
                st = Some(g);
                if won {
                    break;
                }
            }
            let st = st.expect("at least one attempt");
            prestige = st.player_prestige
                + (econ("X_BONUS")
                    * match st.outcome {
                        ScenarioOutcome::MajorVictory => 150.0,
                        ScenarioOutcome::MinorVictory => 80.0,
                        _ => 0.0,
                    }) as i32;
            core = st.extract_core_army();
            simulate_hq(camp, &mut core, &mut prestige, camp.scenarios[(idx + 1).min(camp.scenarios.len() - 1)].year());
        }
        fixtures
    }

    /// Difficulty calibration data: for every battle, with the core army the campaign is likely to
    /// bring (`campaign_core_fixtures`), five attempts (five seeds) with practically no turn limit;
    /// prints the turn each attempt was won ("-" = not won in three times the current limit).
    /// `cargo test --release calibrate_difficulty -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn calibrate_difficulty() {
        use crate::ai::AiKind::Tactical;
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        println!("kampania;scenariusz;limit;wielkie_do;rdzen;tury_zwyciestwa;miejsca_rdzenia;prestiz");
        let rows: Vec<String> = std::thread::scope(|scope| {
            let handles: Vec<_> = campaigns
                .iter()
                .map(|camp| {
                    scope.spawn(move || {
                        let fixtures = campaign_core_fixtures(camp);
                        let mut out = Vec::new();
                        for (idx, sc) in camp.scenarios.iter().enumerate() {
                            let (core, prestige) = &fixtures[idx];
                            let mut wins = Vec::new();
                            for seed in 0..5u64 {
                                let c = if core.is_empty() { None } else { Some(core.as_slice()) };
                                let mut g = GameState::new_with_core(camp.clone(), idx, c, Some(*prestige));
                                g.rng_state = g.rng_state.wrapping_add(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                                g.fow_enabled = true;
                                g.recompute_visibility();
                                g.enter_deployment_phase();
                                g.finish_deployment();
                                let open: u32 = std::env::var("BLITZ_OPEN").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
                                g.max_turns *= open;
                                g.prestige_per_turn = (g.prestige_per_turn as f64 * econ("X_INCOME")) as i32;
                                play_battle(&mut g, Tactical, Tactical);
                                wins.push(if g.outcome != ScenarioOutcome::Defeat { g.turn.to_string() } else { "-".into() });
                            }
                            let slots = sc.units.iter().filter(|u| u.faction == camp.meta.player_faction.id && u.is_core).count();
                            out.push(format!(
                                "{};{};{};{};{};{};{};{}",
                                camp.meta.id,
                                sc.id,
                                sc.max_turns,
                                sc.major_victory_turns,
                                core.len(),
                                wins.join(","),
                                slots,
                                prestige
                            ));
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        for r in rows {
            println!("{}", r);
        }
    }

    /// Campaign cores like [`campaign_core_fixtures`], cached in the file named by
    /// BLITZ_FIXTURES (computed and saved when the file is missing), so that AI variants are
    /// compared on the same armies.
    fn cached_fixtures(camp: &LoadedCampaign) -> Vec<(Vec<CoreUnit>, i32)> {
        let Ok(dir) = std::env::var("BLITZ_FIXTURES") else {
            return campaign_core_fixtures(camp);
        };
        let path = Path::new(&dir).join(format!("{}.json", camp.meta.id));
        if let Some(f) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            return f;
        }
        let f = campaign_core_fixtures(camp);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&path, serde_json::to_string(&f).unwrap());
        f
    }

    /// Every battle at one difficulty (BLITZ_LEVEL, default easy) with the cached campaign cores,
    /// BLITZ_SEEDS seeds each (default 4): prints battles not always won and the total.
    /// `BLITZ_FIXTURES=dir cargo test --release battles_at_level -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn battles_at_level() {
        use crate::ai::AiKind::Tactical;
        use crate::game::Difficulty;
        let level = std::env::var("BLITZ_LEVEL").ok().and_then(|v| Difficulty::from_id(&v)).unwrap_or(Difficulty::Easy);
        let seeds: u64 = std::env::var("BLITZ_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        let rows: Vec<(String, u64)> = std::thread::scope(|scope| {
            let handles: Vec<_> = campaigns
                .iter()
                .map(|camp| {
                    scope.spawn(move || {
                        let fixtures = cached_fixtures(camp);
                        let mut out = Vec::new();
                        for (idx, sc) in camp.scenarios.iter().enumerate() {
                            let (core, prestige) = &fixtures[idx];
                            let mut wins = 0;
                            for seed in 0..seeds {
                                let c = if core.is_empty() { None } else { Some(core.as_slice()) };
                                let mut g = GameState::new_with_core(camp.clone(), idx, c, Some(*prestige));
                                g.rng_state = g.rng_state.wrapping_add((seed + 7).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                                g.apply_difficulty(level);
                                g.fow_enabled = true;
                                g.recompute_visibility();
                                g.enter_deployment_phase();
                                g.finish_deployment();
                                play_battle(&mut g, Tactical, Tactical);
                                wins += (g.outcome != ScenarioOutcome::Defeat) as u64;
                            }
                            out.push((format!("{}:{}", camp.meta.id, sc.id), wins));
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let total: u64 = rows.iter().map(|r| r.1).sum();
        let mut weak: Vec<String> = rows.iter().filter(|r| r.1 < seeds).map(|r| format!("{}={}", r.0, r.1)).collect();
        weak.sort();
        println!("SŁABE {}", weak.join(" "));
        println!("RAZEM {}/{} (zawsze wygrane {}/{})", total, rows.len() as u64 * seeds, rows.iter().filter(|r| r.1 == seeds).count(), rows.len());
    }

    /// The hardest battles at the easy level: each listed battle (BLITZ_WALLS="camp:scenario,...",
    /// default: the battles the tactical AI could not win) played with the likely campaign core
    /// on five seeds; prints wins and the objectives held at the end.
    /// `cargo test --release walls_easy -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn walls_easy() {
        use crate::ai::AiKind::Tactical;
        use crate::game::Difficulty;
        const DEFAULT: &str = "civil_war:hampton_roads_1862,ww1_east:08_albion,ww1_east:09_caporetto,ww1_east:10_piave,ww1_east:11_vittorio_finale,ww1_west:05b_gallipoli,ww1_west:12_amiens,ww1_west:13_hindenburg,galactic_civil_war:05_hoth_echo_base,galactic_civil_war:07_sullust_factories,galactic_civil_war:08_endor_shield";
        let list = std::env::var("BLITZ_WALLS").unwrap_or_else(|_| DEFAULT.to_string());
        let wanted: Vec<(String, String)> =
            list.split(',').filter_map(|p| p.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))).collect();
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        let jobs: Vec<(&LoadedCampaign, usize)> = campaigns
            .iter()
            .flat_map(|c| c.scenarios.iter().enumerate().map(move |(i, sc)| (c, i, sc.id.clone())))
            .filter(|(c, _, id)| wanted.iter().any(|w| w.0 == c.meta.id && &w.1 == id))
            .map(|(c, i, _)| (c, i))
            .collect();
        let rows: Vec<String> = std::thread::scope(|scope| {
            let handles: Vec<_> = jobs
                .iter()
                .map(|&(camp, idx)| {
                    scope.spawn(move || {
                        let fixtures = campaign_core_fixtures(camp);
                        let (core, prestige) = &fixtures[idx];
                        let mut wins = 0;
                        let mut held = Vec::new();
                        for seed in 0..5u64 {
                            let c = if core.is_empty() { None } else { Some(core.as_slice()) };
                            let mut g = GameState::new_with_core(camp.clone(), idx, c, Some(*prestige));
                            g.rng_state = g.rng_state.wrapping_add(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                            g.apply_difficulty(Difficulty::Easy);
                            g.fow_enabled = true;
                            g.recompute_visibility();
                            g.enter_deployment_phase();
                            g.finish_deployment();
                            let t = play_battle(&mut g, Tactical, Tactical);
                            if g.outcome != ScenarioOutcome::Defeat {
                                wins += 1;
                                held.push(format!("T{}", g.turn));
                            } else {
                                let (_, tot) = g.victory_hex_counts();
                                held.push(format!("{}/{}", t.best_held, tot));
                            }
                        }
                        format!("{:<20} {:<26} {}/5  {}", camp.meta.id, camp.scenarios[idx].id, wins, held.join(" "))
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let total: usize = rows.iter().map(|r| r.split_whitespace().nth(2).unwrap()[..1].parse::<usize>().unwrap()).sum();
        for r in &rows {
            println!("{}", r);
        }
        println!("razem wygranych: {}/{}", total, rows.len() * 5);
    }

    /// Why a battle is not won: for the listed battles (BLITZ_WALLS="camp:scenario,..."), one
    /// attempt with the likely campaign core and three times the turns, traced.
    #[test]
    #[ignore]
    fn diagnose_walls() {
        use crate::ai::AiKind::Tactical;
        let wanted: Vec<(String, String)> = std::env::var("BLITZ_WALLS")
            .unwrap_or_default()
            .split(',')
            .filter_map(|p| p.split_once(':').map(|(a, b)| (a.to_string(), b.to_string())))
            .collect();
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        for camp in campaigns.iter().filter(|c| wanted.iter().any(|w| w.0 == c.meta.id)) {
            let fixtures = cached_fixtures(camp);
            for (idx, sc) in camp.scenarios.iter().enumerate() {
                if !wanted.iter().any(|w| w.0 == camp.meta.id && w.1 == sc.id) {
                    continue;
                }
                let (core, prestige) = &fixtures[idx];
                // BLITZ_DIAG_SEEDS=n: n attempts at the easy limit instead of one at three times it.
                let diag_seeds: Option<u64> = std::env::var("BLITZ_DIAG_SEEDS").ok().and_then(|v| v.parse().ok());
                for seed in 0..diag_seeds.unwrap_or(1) {
                let c = if core.is_empty() { None } else { Some(core.as_slice()) };
                let mut g = GameState::new_with_core(camp.clone(), idx, c, Some(*prestige));
                g.rng_state = g.rng_state.wrapping_add(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                g.fow_enabled = true;
                g.recompute_visibility();
                g.enter_deployment_phase();
                g.finish_deployment();
                let units0 = |g: &GameState, side| g.units.iter().filter(|u| u.side == side && u.strength > 0).count();
                let (p0, e0) = (units0(&g, Side::Player), units0(&g, Side::Enemy));
                if std::env::var("BLITZ_WALLS_TYPES").is_ok() {
                    for side in [Side::Player, Side::Enemy] {
                        let mut t: Vec<String> = g
                            .units
                            .iter()
                            .filter(|u| u.side == side && u.strength > 0)
                            .map(|u| format!("{}:s{}*{}", u.type_id, u.strength, u.stars()))
                            .collect();
                        t.sort();
                        println!("  {:?} prestiż {} | {}", side, if side == Side::Player { g.player_prestige } else { g.enemy_prestige }, t.join(" "));
                    }
                }
                let objs: Vec<String> = g
                    .objectives
                    .values()
                    .filter(|o| o.is_victory_hex)
                    .map(|o| format!("{}({},{}){:?}", o.name, o.pos.col, o.pos.row, o.owner.map(|s| if s == Side::Player { 'G' } else { 'W' })))
                    .collect();
                if diag_seeds.is_some() {
                    g.apply_difficulty(crate::game::Difficulty::Easy);
                } else {
                    g.max_turns *= 3;
                    g.scenario.max_turns = g.max_turns;
                }
                let t = play_battle(&mut g, Tactical, Tactical);
                let (own, tot) = g.victory_hex_counts();
                let still: Vec<String> = g
                    .objectives
                    .values()
                    .filter(|o| o.is_victory_hex && o.owner != Some(Side::Player))
                    .map(|o| {
                        let held = g.unit_at_ground(o.pos).map(|u| format!("{} s{} o{}", u.type_id, u.strength, u.entrenchment)).unwrap_or("pusty".into());
                        format!("{} [{}]", o.name, held)
                    })
                    .collect();
                println!(
                    "{}:{} {:?} | oddz. {}v{} -> {}v{} | cele max {}/{} koniec {}/{} | straty G {}% W {}% | tura {} | cele: {}\n    nie zdobyte: {}",
                    camp.meta.id,
                    sc.id,
                    g.outcome,
                    p0,
                    e0,
                    units0(&g, Side::Player),
                    units0(&g, Side::Enemy),
                    t.best_held,
                    tot,
                    own,
                    tot,
                    100 * t.player_lost / t.player_total.max(1),
                    100 * t.enemy_lost / t.enemy_total.max(1),
                    g.turn,
                    objs.join(" "),
                    still.join("; ")
                );
                }
            }
        }
    }

    /// Balance check: every battle played three times (three random seeds) with fresh armies,
    /// the tactical AI on both sides, the fog of war on; prints the share won.
    /// `cargo test --release balance_win_rate -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn balance_win_rate() {
        use crate::ai::AiKind::Tactical;
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        let (mut n, mut major, mut minor) = (0, 0, 0);
        for camp in &campaigns {
            let (mut cn, mut cw) = (0, 0);
            for idx in 0..camp.scenarios.len() {
                // BLITZ_SEED_BASE picks other seeds (a check the calibration has not seen).
                let base: u64 = std::env::var("BLITZ_SEED_BASE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                for seed in base..base + 3 {
                    let mut g = GameState::new(camp.clone(), idx, None);
                    g.rng_state = g.rng_state.wrapping_add(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    g.fow_enabled = true;
                    g.recompute_visibility();
                    g.enter_deployment_phase();
                    g.finish_deployment();
                    play_battle(&mut g, Tactical, Tactical);
                    n += 1;
                    cn += 1;
                    match g.outcome {
                        ScenarioOutcome::MajorVictory => major += 1,
                        ScenarioOutcome::MinorVictory => minor += 1,
                        _ => {}
                    }
                    if g.outcome != ScenarioOutcome::Defeat {
                        cw += 1;
                    }
                }
            }
            println!("{:<24} wygrane {:>3}%", camp.meta.id, 100 * cw / cn.max(1));
        }
        println!(
            "RAZEM: {} bitew, wielkie {}, zwykłe {}, wygrane {:.0}%",
            n,
            major,
            minor,
            100.0 * (major + minor) as f64 / n as f64
        );
    }

    /// Turn-limit calibration: every battle played three times (three random seeds) with fresh
    /// armies and twice the turns, the tactical AI on both sides; prints the turn each attempt was
    /// won and a proposed limit: the median winning turn plus 10%, never shorter than now and at
    /// most 1.6 times longer, the major-victory deadline scaled in the same proportion. Battles
    /// not won in at least two attempts keep their limits and are marked for review.
    /// `cargo test --release calibrate_turn_limits -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn calibrate_turn_limits() {
        use crate::ai::AiKind::Tactical;
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        println!("kampania;scenariusz;limit;wielkie_do;tury_zwyciestwa;nowy_limit;nowe_wielkie_do;uwagi");
        for camp in &campaigns {
            for (idx, sc) in camp.scenarios.iter().enumerate() {
                let mut wins: Vec<u32> = Vec::new();
                let mut runs = Vec::new();
                for seed in 0..3u64 {
                    let mut g = GameState::new(camp.clone(), idx, None);
                    g.rng_state = g.rng_state.wrapping_add(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    g.fow_enabled = true;
                    g.recompute_visibility();
                    g.enter_deployment_phase();
                    g.finish_deployment();
                    g.max_turns *= 2;
                    play_battle(&mut g, Tactical, Tactical);
                    if g.outcome != ScenarioOutcome::Defeat {
                        wins.push(g.turn);
                        runs.push(g.turn.to_string());
                    } else {
                        runs.push("-".to_string());
                    }
                }
                let (old_max, old_major) = (sc.max_turns, sc.major_victory_turns);
                let (new_max, new_major, note) = if wins.len() >= 2 {
                    wins.sort_unstable();
                    // The median of three attempts, a lost attempt counting as the slowest.
                    let median = wins[1];
                    let target = ((median as f64) * 1.1).ceil() as u32;
                    let cap = ((old_max as f64) * 1.6).round() as u32;
                    let new_max = target.clamp(old_max, cap);
                    let new_major = (((new_max as f64) * old_major as f64 / old_max as f64).round() as u32).max(old_major);
                    (new_max, new_major, if target > cap { "limit przycięty do ×1,6" } else { "" })
                } else {
                    (old_max, old_major, "do przeglądu: AI nie wygrywa mimo podwójnego czasu")
                };
                println!(
                    "{};{};{};{};{};{};{};{}",
                    camp.meta.id, sc.id, old_max, old_major, runs.join(","), new_max, new_major, note
                );
            }
        }
    }

    /// The Campaign HQ run by the language-model commander: it is shown the core, the prices and
    /// the next battle, and its plan is applied by the game's HQ rules (replacements, upgrades
    /// along a unit's line, overstrength for veterans, recruits up to the core limit). Returns what
    /// was done (the plan first) or why the commander could not be asked.
    fn agent_hq(
        camp: &LoadedCampaign,
        cfg: &crate::ai::llm::LlmConfig,
        core: &mut Vec<CoreUnit>,
        prestige: &mut i32,
        next: usize,
    ) -> Result<Vec<String>, String> {
        use crate::app::MAX_CORE_UNITS;
        let sc = &camp.scenarios[next];
        let year = sc.year();
        let fid = camp.meta.player_faction.id.clone();
        let reinforce_cost = |cu: &CoreUnit, elite: bool| {
            let cost = camp.unit_types.get(&cu.type_id).map(|u| u.cost).unwrap_or(100);
            let base = ((cost * (10 - cu.strength).max(0)) as f64 / 10.0).ceil() as i32;
            if elite { (base * 3) / 2 } else { base }.max(10)
        };
        let mut b = format!(
            "Następna bitwa: {} ({}, {}). {}\nPrestiż do wydania: {}. Limit rdzenia: {} oddziałów.\n\nRdzeń (numer: oddział):\n",
            sc.name, sc.date, sc.location, sc.briefing, prestige, MAX_CORE_UNITS
        );
        for (i, cu) in core.iter().enumerate() {
            let ut = camp.unit_types.get(&cu.type_id);
            let ups: Vec<String> = ut
                .map(|t| {
                    t.upgrades_to
                        .iter()
                        .filter_map(|id| camp.unit_types.get(id))
                        .filter(|to| to.is_available_in_year(year))
                        .map(|to| format!("{} za {}", to.id, upgrade_cost(t, to)))
                        .collect()
                })
                .unwrap_or_default();
            b.push_str(&format!(
                "{}: {} [{}] siła {} doświadczenie {} ({} ★){}{}{}\n",
                i,
                cu.name,
                cu.type_id,
                cu.strength,
                cu.experience,
                cu.stars(),
                if cu.strength < 10 { format!("; uzupełnienie zwykłe {} / elitarne {}", reinforce_cost(cu, false), reinforce_cost(cu, true)) } else { String::new() },
                if ups.is_empty() { String::new() } else { format!("; ulepszenia: {}", ups.join(", ")) },
                if cu.stars() >= 1 && cu.strength >= 10 && cu.strength < cu.max_overstrength() {
                    format!("; przepełnienie +1 za {}", ut.map(overstrength_step_cost).unwrap_or(0))
                } else {
                    String::new()
                }
            ));
        }
        b.push_str("\nDo werbunku (id: nazwa, klasa, koszt):\n");
        for t in camp.unit_list.iter().filter(|t| (t.faction == fid || t.faction == "any") && t.cost > 0 && !t.is_transport() && t.is_available_in_year(year)) {
            b.push_str(&format!("- {}: {}, {:?}, {}\n", t.id, t.name, t.class, t.cost));
        }
        let plan = crate::ai::llm::hq_plan(cfg, &b)?;
        let mut done = vec![format!("plan: {}", plan.plan.trim())];
        for r in &plan.reinforce {
            let Some(cu) = core.get_mut(r.unit) else { continue };
            if cu.strength >= 10 {
                continue;
            }
            let cost = reinforce_cost(cu, r.elite);
            if *prestige < cost {
                done.push(format!("brak prestiżu na uzupełnienie {}", cu.name));
                continue;
            }
            *prestige -= cost;
            let old = cu.strength;
            cu.strength = 10;
            if !r.elite {
                cu.experience = (cu.experience * old) / 10;
            }
            done.push(format!("uzupełnienie {} {}", if r.elite { "elitarne" } else { "zwykłe" }, cu.name));
        }
        for u in &plan.upgrade {
            let Some(cu) = core.get_mut(u.unit) else { continue };
            let (Some(from), Some(to)) = (camp.unit_types.get(&cu.type_id), camp.unit_types.get(&u.to)) else { continue };
            if !from.upgrades_to.contains(&u.to) || !to.is_available_in_year(year) {
                done.push(format!("ulepszenie {} → {} niedozwolone", cu.name, u.to));
                continue;
            }
            let cost = upgrade_cost(from, to);
            if *prestige < cost {
                done.push(format!("brak prestiżu na ulepszenie {}", cu.name));
                continue;
            }
            *prestige -= cost;
            done.push(format!("ulepszenie {} → {}", cu.name, to.short));
            cu.type_id = to.id.clone();
        }
        for &i in &plan.overstrength {
            let Some(cu) = core.get_mut(i) else { continue };
            let Some(ut) = camp.unit_types.get(&cu.type_id) else { continue };
            let cost = overstrength_step_cost(ut);
            if cu.stars() >= 1 && cu.strength >= 10 && cu.strength < cu.max_overstrength() && *prestige >= cost {
                *prestige -= cost;
                cu.strength += 1;
                done.push(format!("przepełnienie {} → {}", cu.name, cu.strength));
            }
        }
        for id in &plan.recruit {
            let Some(t) = camp.unit_types.get(id) else { continue };
            let ok = (t.faction == fid || t.faction == "any") && t.cost > 0 && !t.is_transport() && t.is_available_in_year(year);
            if !ok || core.len() >= MAX_CORE_UNITS || *prestige < t.cost {
                done.push(format!("werbunek {} pominięty", id));
                continue;
            }
            *prestige -= t.cost;
            core.push(CoreUnit {
                type_id: t.id.clone(),
                name: format!("{} (nowy)", t.name),
                strength: 10,
                experience: 0,
                transport_id: None,
                heroes: Vec::new(),
            });
            done.push(format!("werbunek {}", t.short));
        }
        Ok(done)
    }

    /// The language-model commander plays a whole campaign as the player (fog of war on: it is told
    /// only what the player would see) against the tactical AI, and learns: after every battle it
    /// gets a report and rewrites its doctrine, which goes into every later prompt. A lost battle is
    /// replayed (up to BLITZ_ATTEMPTS, default 3). Progress goes line by line to BLITZ_LLM_LOG.
    /// State (battle, core, prestige) and doctrine are saved after every battle to BLITZ_LLM_STATE,
    /// so an interrupted run resumes. Sends paid requests / uses plan limits:
    /// `BLITZ_LLM_PLAYTEST=1 BLITZ_LLM_ACP=claude-agent-acp BLITZ_LLM_CAMPAIGN=ww1_west BLITZ_LEVEL=sredni
    ///  BLITZ_LLM_LOG=… BLITZ_LLM_STATE=… cargo test --release llm_train_campaign -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn llm_train_campaign() {
        use crate::ai::llm::{debrief, LlmConfig, Transport};
        use crate::ai::AiKind;
        use crate::game::Difficulty;
        use std::io::Write;
        if std::env::var("BLITZ_LLM_PLAYTEST").as_deref() != Ok("1") {
            println!("Ta rozgrywka wysyła zapytania do modelu. Uruchom z BLITZ_LLM_PLAYTEST=1.");
            return;
        }
        let mut cfg = LlmConfig::default();
        if let Ok(m) = std::env::var("BLITZ_LLM_MODEL") {
            cfg.model = m;
        }
        if let Ok(e) = std::env::var("BLITZ_LLM_EFFORT") {
            cfg.effort = e;
        }
        if let Ok(c) = std::env::var("BLITZ_LLM_ACP") {
            cfg.transport = Transport::Acp(c);
        }
        // BLITZ_LLM_TURN_MODEL: a cheaper model for the turns (default for an ACP agent: claude-sonnet-5-5;
        // empty = the main model throughout); the main model writes debriefs and runs the HQ.
        cfg.turn_model = match std::env::var("BLITZ_LLM_TURN_MODEL") {
            Ok(m) if m.is_empty() => None,
            Ok(m) => Some(m),
            Err(_) if matches!(cfg.transport, Transport::Acp(_)) => Some("claude-sonnet-5-5".to_string()),
            Err(_) => None,
        };
        // BLITZ_LLM_GUIDANCE: standing orders from high command (default: keep the army alive).
        cfg.guidance = Some(std::env::var("BLITZ_LLM_GUIDANCE").unwrap_or_else(|_| {
            "Oszczędzaj oddziały i nabijaj im doświadczenie. Oddziały rdzenia przechodzą z bitwy do bitwy razem z \
             doświadczeniem i gwiazdkami (★), które dają premie do ataku i obrony; weteran jest wart kilku rekrutów. \
             Zniszczony oddział przepada na całą kampanię. Dlatego: atakuj tylko przy dobrym stosunku strat, najpierw \
             zmiękczaj cel artylerią i ostrzałem, potem szturmuj świeżym oddziałem; osłabione oddziały (siła ≤ 5) \
             wycofuj z linii i uzupełniaj (resupply/wycofanie), zanim zginą; nie zostawiaj pojedynczych oddziałów \
             na pastwę kontrataku; doświadczenie zbiera ten, kto walczy i przeżywa — rozdzielaj walkę tak, by \
             zdobywało je wiele oddziałów rdzenia. Zwycięstwo jest konieczne, ale nie za cenę wykrwawienia armii."
                .to_string()
        }));
        let camp_id = std::env::var("BLITZ_LLM_CAMPAIGN").unwrap_or_else(|_| "ww1_west".into());
        let level = std::env::var("BLITZ_LEVEL").ok().and_then(|v| Difficulty::from_id(&v)).unwrap_or(Difficulty::Medium);
        let attempts: u32 = std::env::var("BLITZ_ATTEMPTS").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
        let log_path = std::env::var("BLITZ_LLM_LOG").ok();
        let state_path = std::env::var("BLITZ_LLM_STATE").ok();
        let camp = load_all_campaigns(Path::new("campaigns")).unwrap().into_iter().find(|c| c.meta.id == camp_id).expect("campaign");
        let started = std::time::Instant::now();
        let log = |line: String| {
            let stamped = format!("[{:>6.1} min] {}", started.elapsed().as_secs_f64() / 60.0, line);
            println!("{}", stamped);
            if let Some(p) = &log_path {
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                    let _ = writeln!(f, "{}", stamped);
                }
            }
        };

        #[derive(serde::Serialize, serde::Deserialize)]
        struct TrainState {
            idx: usize,
            prestige: i32,
            core: Vec<CoreUnit>,
            doctrine: Vec<String>,
            results: Vec<String>,
        }
        let mut state = state_path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str::<TrainState>(&t).ok())
            .unwrap_or(TrainState { idx: 0, prestige: camp.scenarios[0].player_prestige, core: Vec::new(), doctrine: Vec::new(), results: Vec::new() });
        // A new campaign starts with the starting doctrine; a resumed one with its own.
        if state.doctrine.is_empty() {
            state.doctrine = cfg.doctrine();
        }
        cfg.set_doctrine(state.doctrine.clone());
        let save = |st: &TrainState| {
            if let Some(p) = &state_path {
                let _ = std::fs::write(p, serde_json::to_string_pretty(st).unwrap());
            }
        };
        log(format!(
            "Kampania „{}” ({} bitew), poziom {}, dowódca LLM przez {}, przeciwnik: AI taktyczne, mgła wojny włączona; start od bitwy {}",
            camp.meta.name,
            camp.scenarios.len(),
            level.label(),
            cfg.transport.label(),
            state.idx + 1
        ));

        let mut failures_in_row = 0u32;
        'campaign: loop {
            let idx = state.idx;
            let sc = &camp.scenarios[idx];
            let mut won_state = None;
            for attempt in 1..=attempts {
                let core_opt = if state.core.is_empty() { None } else { Some(state.core.as_slice()) };
                let mut g = GameState::new_with_core(camp.clone(), idx, core_opt, Some(state.prestige));
                g.rng_state = g.rng_state.wrapping_add((attempt as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                g.apply_difficulty(level);
                g.fow_enabled = true;
                g.recompute_visibility();
                cfg.forget();
                g.enter_deployment_phase();
                g.finish_deployment();
                let own_strength = |g: &GameState| g.units.iter().filter(|u| u.side == Side::Player && u.strength > 0).map(|u| u.strength).sum::<i32>();
                let start_strength = own_strength(&g);
                let enemy_ids_start: std::collections::HashSet<u32> = g.units.iter().filter(|u| u.side == Side::Enemy).map(|u| u.id).collect();
                log(format!(
                    "=== Bitwa {}/{}: {} ({}), podejście {}/{}, limit {} tur, wielkie zwycięstwo do tury {}",
                    idx + 1,
                    camp.scenarios.len(),
                    sc.name,
                    sc.date,
                    attempt,
                    attempts,
                    g.max_turns,
                    g.major_victory_turns
                ));
                let mut report: Vec<String> = Vec::new();
                while g.outcome == ScenarioOutcome::Ongoing && g.turn <= g.max_turns + 1 {
                    let turn = g.turn;
                    let notes = crate::ai::run_side_turn(&mut g, Side::Player, AiKind::Llm, &cfg);
                    let failed = notes.iter().any(|n| n.contains("niedostępny"));
                    for n in notes.iter().filter(|n| n.starts_with("Ulepsz") || n.starts_with("Uzupełni") || n.starts_with("Rozkazy z tury")) {
                        log(format!("   ⚙ {}", n));
                    }
                    failures_in_row = if failed { failures_in_row + 1 } else { 0 };
                    let (own_obj, tot) = g.victory_hex_counts();
                    let visible_foes = g.units.iter().filter(|u| u.side == Side::Enemy && u.strength > 0 && g.visible_hexes.contains(&u.pos)).count();
                    let own_units = g.units.iter().filter(|u| u.side == Side::Player && u.strength > 0).count();
                    let plan = cfg.plans().last().cloned().unwrap_or_default();
                    let line = format!(
                        "tura {:>2}/{}: cele {}/{}, oddziały {} (siła {}), widoczni wrogowie {}{} | {}",
                        turn,
                        g.max_turns,
                        own_obj,
                        tot,
                        own_units,
                        own_strength(&g),
                        visible_foes,
                        if failed { " | LLM NIEDOSTĘPNY, turę zagrało AI taktyczne" } else { "" },
                        if failed { notes.join(" ") } else { plan.clone() }
                    );
                    log(line.clone());
                    // In a kept-open session the commander remembers its own plans: the report
                    // carries only what happened.
                    let remembers = matches!(cfg.transport, Transport::Acp(_)) && cfg.turn_model.is_none();
                    report.push(if remembers { line.split(" | ").next().unwrap_or(&line).to_string() } else { line });
                    if failures_in_row >= 5 {
                        log("!!! 5 nieudanych zapytań z rzędu — przerywam (stan zapisany, można wznowić).".into());
                        save(&state);
                        break 'campaign;
                    }
                    if g.outcome == ScenarioOutcome::Ongoing {
                        g.end_player_turn();
                        crate::ai::run_side_turn(&mut g, Side::Enemy, AiKind::Tactical, &cfg);
                        g.end_enemy_turn();
                    }
                }
                let (own_obj, tot) = g.victory_hex_counts();
                let destroyed = enemy_ids_start
                    .iter()
                    .filter(|id| g.unit_by_id(**id).map(|u| u.strength <= 0).unwrap_or(true))
                    .count();
                let summary = format!(
                    "Wynik: {:?} w turze {} z {}; cele {}/{}; twoja siła {} → {}; zniszczone oddziały wroga z początkowego składu: {}",
                    g.outcome,
                    g.turn.min(g.max_turns),
                    g.max_turns,
                    own_obj,
                    tot,
                    start_strength,
                    own_strength(&g),
                    destroyed
                );
                log(format!("--- {}", summary));
                let mut full = format!("Bitwa: {} ({}), podejście {}.\n{}\nPrzebieg (tura po turze):\n", sc.name, sc.date, attempt, summary);
                full.push_str(&report.join("\n"));
                match debrief(&cfg, &full) {
                    Ok(lessons) => {
                        log(format!("Doktryna po bitwie ({} reguł):", lessons.len()));
                        for l in &lessons {
                            log(format!("   • {}", l));
                        }
                        state.doctrine = lessons;
                    }
                    Err(e) => log(format!("Odprawa nieudana: {}", e)),
                }
                state.results.push(format!("{} — podejście {}: {:?} (tura {}/{})", sc.name, attempt, g.outcome, g.turn.min(g.max_turns), g.max_turns));
                save(&state);
                if g.outcome != ScenarioOutcome::Defeat {
                    won_state = Some(g);
                    break;
                }
            }
            let Some(g) = won_state else {
                log(format!("KONIEC: bitwa „{}” przegrana {} razy — kampania nieukończona.", sc.name, attempts));
                break;
            };
            let bonus = match g.outcome {
                ScenarioOutcome::MajorVictory => 150,
                ScenarioOutcome::MinorVictory => 80,
                _ => 0,
            };
            state.prestige = g.player_prestige + bonus;
            state.core = g.extract_core_army();
            let Some(next) = g.next_scenario_index() else {
                log(format!("KAMPANIA UKOŃCZONA! Wyniki: {}", state.results.join("; ")));
                state.idx = camp.scenarios.len();
                save(&state);
                break;
            };
            let hq = match agent_hq(&camp, &cfg, &mut state.core, &mut state.prestige, next) {
                Ok(done) => done,
                Err(e) => {
                    log(format!("Sztab agenta niedostępny ({}); Sztab prowadzi automat.", e));
                    simulate_hq(&camp, &mut state.core, &mut state.prestige, camp.scenarios[next].year())
                }
            };
            log(format!("Sztab: {} | rdzeń {} oddziałów, prestiż {}", if hq.is_empty() { "bez zmian".into() } else { hq.join("; ") }, state.core.len(), state.prestige));
            state.idx = next;
            save(&state);
        }
        let u = *cfg.usage.lock().unwrap();
        log(format!("Zapytania do modelu: {} (nieudane {})", u.calls, u.failures));
    }

    /// Medium-level calibration along the campaign itself: each campaign is walked battle by
    /// battle with the army the medium level actually produces; every battle is measured in
    /// three attempts with practically no limit, and its limit set so that the slowest of three
    /// winning attempts still fits (barely, with replays) — but never below what the easy level needs to be sure
    /// (`Difficulty::Easy` × limit ≥ the slowest win). The battle is then replayed with that limit
    /// and the army of the won attempt goes on. Prints `campaign;scenario;old;new;wins`.
    /// `cargo test --release calibrate_medium_chain -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn calibrate_medium_chain() {
        use crate::ai::AiKind::Tactical;
        use crate::game::Difficulty;
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        let rows: Vec<String> = std::thread::scope(|scope| {
            let handles: Vec<_> = campaigns
                .iter()
                .map(|camp| {
                    scope.spawn(move || {
                        let mut out = Vec::new();
                        let mut camp = camp.clone();
                        let mut idx = 0usize;
                        let mut prestige = camp.scenarios[0].player_prestige;
                        let mut core: Vec<CoreUnit> = Vec::new();
                        let mut seen = std::collections::HashSet::new();
                        let fresh = |camp: &LoadedCampaign, idx: usize, core: &Vec<CoreUnit>, prestige: i32, seed: u64| {
                            let c = if core.is_empty() { None } else { Some(core.as_slice()) };
                            let mut g = GameState::new_with_core(camp.clone(), idx, c, Some(prestige));
                            g.rng_state = g.rng_state.wrapping_add(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                            g.fow_enabled = true;
                            g.recompute_visibility();
                            g.enter_deployment_phase();
                            g.finish_deployment();
                            g
                        };
                        while seen.insert(idx) {
                            let old = camp.scenarios[idx].max_turns;
                            let mut wins = Vec::new();
                            for seed in 0..3u64 {
                                let mut g = fresh(&camp, idx, &core, prestige, seed);
                                g.max_turns = old * 3;
                                // Same enemy income per turn as at the scenario's own limit.
                                g.scenario.max_turns = g.max_turns;
                                play_battle(&mut g, Tactical, Tactical);
                                if g.outcome != ScenarioOutcome::Defeat {
                                    wins.push(g.turn);
                                }
                            }
                            wins.sort_unstable();
                            // Barely: with three winning attempts the slowest one still fits; with two,
                            // the slower plus 10%.
                            let new = match wins.len() {
                                3 => wins[2],
                                2 => ((wins[1] as f64) * 1.1).ceil() as u32,
                                _ => old,
                            };
                            let new = if wins.is_empty() {
                                new
                            } else {
                                let easy_needs = (*wins.last().unwrap() as f64 / Difficulty::Easy.factor()).ceil() as u32;
                                new.max(easy_needs)
                            };
                            let major = ((new as f64) * camp.scenarios[idx].major_victory_turns as f64 / old as f64).round().max(1.0) as u32;
                            camp.scenarios[idx].max_turns = new;
                            camp.scenarios[idx].major_victory_turns = major;
                            out.push(format!(
                                "{};{};{};{};{}",
                                camp.meta.id,
                                camp.scenarios[idx].id,
                                old,
                                new,
                                wins.iter().map(|w| w.to_string()).collect::<Vec<_>>().join(",")
                            ));
                            // Play the battle at its new limit, as a player would (up to three tries).
                            let mut last = None;
                            for seed in 10..13u64 {
                                let mut g = fresh(&camp, idx, &core, prestige, seed);
                                play_battle(&mut g, Tactical, Tactical);
                                let won = g.outcome != ScenarioOutcome::Defeat;
                                last = Some(g);
                                if won {
                                    break;
                                }
                            }
                            let st = last.unwrap();
                            prestige = st.player_prestige
                                + match st.outcome {
                                    ScenarioOutcome::MajorVictory => 150,
                                    ScenarioOutcome::MinorVictory => 80,
                                    _ => 0,
                                };
                            let next = if st.outcome != ScenarioOutcome::Defeat {
                                st.next_scenario_index()
                            } else if idx + 1 < camp.scenarios.len() {
                                Some(idx + 1)
                            } else {
                                None
                            };
                            core = st.extract_core_army();
                            let year = camp.scenarios[next.unwrap_or(idx)].year();
                            simulate_hq(&camp, &mut core, &mut prestige, year);
                            match next {
                                Some(n) => idx = n,
                                None => break,
                            }
                        }
                        out
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        for r in rows {
            println!("{}", r);
        }
    }

    /// Difficulty check: every campaign played at every difficulty, the tactical AI on both sides,
    /// lost battles replayed up to three times, with two different seeds. The goal: the easy
    /// level always completed, the medium one barely, the hard one never.
    /// `cargo test --release playtest_difficulty -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn playtest_difficulty() {
        use crate::ai::AiKind::Tactical;
        use crate::game::Difficulty;
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        // BLITZ_SEEDS: campaign runs per level (default 2); BLITZ_LEVELS: e.g. "latwy,sredni".
        let n_seeds: u64 = std::env::var("BLITZ_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
        let seeds: Vec<u64> = (0..n_seeds).collect();
        let levels: Vec<Difficulty> = std::env::var("BLITZ_LEVELS")
            .ok()
            .map(|v| v.split(',').filter_map(Difficulty::from_id).collect())
            .unwrap_or_else(|| Difficulty::ALL.to_vec());
        let (seeds, levels) = (&seeds, &levels);
        let rows: Vec<String> = std::thread::scope(|scope| {
            let handles: Vec<_> = campaigns
                .iter()
                .map(|camp| {
                    scope.spawn(move || {
                        let mut cells = Vec::new();
                        for &d in levels {
                            let mut done = 0;
                            let mut reached = Vec::new();
                            let mut replays = 0;
                            let mut stuck: Vec<String> = Vec::new();
                            for &seed in seeds {
                                SIM_SETUP.with(|c| c.set(SimSetup { difficulty: d, seed }));
                                let (battles, completed) = simulate_campaign_with(
                                    camp,
                                    SimPlayer::Ai(Tactical),
                                    Tactical,
                                    true,
                                    &crate::ai::llm::LlmConfig::default(),
                                    std::env::var("BLITZ_ATTEMPTS").ok().and_then(|v| v.parse().ok()).unwrap_or(3),
                                );
                                done += completed as usize;
                                reached.push(battles.len().to_string());
                                if !completed {
                                    if let Some(last) = battles.last() {
                                        stuck.push(format!("{}:{}", camp.meta.id, last.name.replace(' ', "_")));
                                    }
                                }
                                replays += battles.iter().map(|b| b.attempts - 1).sum::<u32>();
                            }
                            cells.push(format!("{}/{} (bitwy {}, powt. {})", done, seeds.len(), reached.join("+"), replays));
                            if !stuck.is_empty() {
                                eprintln!("UTKNĘŁO {} {}", d.id(), stuck.join(" "));
                            }
                        }
                        format!("{:<26} {:>3}  {}", camp.meta.id, camp.scenarios.len(), cells.iter().map(|c| format!("{:<30}", c)).collect::<String>())
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        println!("{:<26} {:>3}  {}", "kampania", "bit", levels.iter().map(|d| format!("{:<30}", d.label())).collect::<String>());
        for r in rows {
            println!("{}", r);
        }
    }

    /// Every campaign played twice by the tactical AI on the player's side: against the simple
    /// and against the tactical enemy, with the fog of war on as in the game.
    /// `cargo test --release playtest_campaigns_vs_ai -- --ignored --nocapture`
    /// Every campaign played by the language-model commander on the player's side against the
    /// simple and the tactical enemy, compared with the tactical AI on the player's side.
    /// **Sends paid requests to the Claude API**, so it runs only when asked:
    /// `BLITZ_LLM_PLAYTEST=1 cargo test --release playtest_campaigns_llm_player -- --ignored --nocapture`
    /// Optional: `BLITZ_LLM_CAMPAIGNS=napoleonic,punic_wars`, `BLITZ_LLM_MODEL`, `BLITZ_LLM_EFFORT`
    /// (low/medium/high), `BLITZ_LLM_PARALLEL` (campaign runs at once, default 4), `BLITZ_LLM_ACP`
    /// (an ACP agent command instead of the API, e.g. `claude-agent-acp`).
    #[test]
    #[ignore]
    fn playtest_campaigns_llm_player() {
        use crate::ai::llm::LlmConfig;
        use crate::ai::AiKind;
        use std::sync::{Arc, Mutex};
        if std::env::var("BLITZ_LLM_PLAYTEST").as_deref() != Ok("1") {
            println!("Ta symulacja wysyła płatne zapytania do API Claude. Uruchom z BLITZ_LLM_PLAYTEST=1.");
            return;
        }
        let only: Option<Vec<String>> = std::env::var("BLITZ_LLM_CAMPAIGNS").ok().map(|v| v.split(',').map(|s| s.trim().to_string()).collect());
        let mut cfg = LlmConfig::default();
        if let Ok(m) = std::env::var("BLITZ_LLM_MODEL") {
            cfg.model = m;
        }
        if let Ok(e) = std::env::var("BLITZ_LLM_EFFORT") {
            cfg.effort = e;
        }
        if let Ok(c) = std::env::var("BLITZ_LLM_ACP") {
            cfg.transport = crate::ai::llm::Transport::Acp(c);
        }
        let parallel: usize = std::env::var("BLITZ_LLM_PARALLEL").ok().and_then(|v| v.parse().ok()).unwrap_or(4).max(1);
        let campaigns: Vec<LoadedCampaign> = load_all_campaigns(Path::new("campaigns"))
            .unwrap()
            .into_iter()
            .filter(|c| only.as_ref().map(|o| o.contains(&c.meta.id)).unwrap_or(true))
            .collect();
        // BLITZ_LLM_ENEMIES=taktyczny limits the enemies; BLITZ_ATTEMPTS replays lost battles
        // (both for the LLM player and for the tactical baseline it is compared with).
        let enemies: Vec<AiKind> = std::env::var("BLITZ_LLM_ENEMIES")
            .ok()
            .map(|v| v.split(',').filter_map(|e| AiKind::from_id(e.trim())).collect())
            .filter(|v: &Vec<AiKind>| !v.is_empty())
            .unwrap_or_else(|| vec![AiKind::Basic, AiKind::Tactical]);
        let attempts: u32 = std::env::var("BLITZ_ATTEMPTS").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        // Fuse: after a run of failed requests (e.g. a plan limit reached) no new campaign starts,
        // so turns played by the fallback AI do not pass for the language model's results.
        let blown = std::sync::atomic::AtomicBool::new(false);
        let model = match cfg.transport {
            crate::ai::llm::Transport::Api => format!("model {}, namysł {}", cfg.model, cfg.effort),
            crate::ai::llm::Transport::Acp(_) => "model i namysł wybiera agent".to_string(),
        };
        println!("Połączenie {}, {}, {} kampanii, równolegle {}", cfg.transport.label(), model, campaigns.len(), parallel);

        // Jobs: every campaign against both enemies, run `parallel` at a time.
        let jobs: Vec<(usize, AiKind)> = (0..campaigns.len()).flat_map(|c| enemies.iter().map(move |&e| (c, e))).collect();
        let queue = Arc::new(Mutex::new(jobs.clone()));
        type Run = (usize, AiKind, Vec<SimBattle>, bool);
        let results: Arc<Mutex<Vec<Run>>> = Arc::default();
        let started = std::time::Instant::now();
        std::thread::scope(|scope| {
            for _ in 0..parallel {
                let (queue, results, campaigns, cfg, blown) = (queue.clone(), results.clone(), &campaigns, &cfg, &blown);
                scope.spawn(move || loop {
                    if blown.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let Some((ci, enemy)) = queue.lock().unwrap().pop() else { break };
                    let camp = &campaigns[ci];
                    let (battles, done) =
                        simulate_campaign_with(camp, SimPlayer::Ai(AiKind::Llm), enemy, true, &cfg.with_own_memory(), attempts);
                    let u = *cfg.usage.lock().unwrap();
                    if u.failures >= 15 && u.failures * 4 > u.calls + u.failures {
                        blown.store(true, std::sync::atomic::Ordering::Relaxed);
                        println!("!!! Zbyt wiele nieudanych zapytań ({} z {}): nie zaczynam kolejnych kampanii.", u.failures, u.calls + u.failures);
                    }
                    println!(
                        "[{:>5.1} min] {} kontra {}: doszła do {} z {}{} | zapytania {} (nieudane {})",
                        started.elapsed().as_secs_f64() / 60.0,
                        camp.meta.id,
                        enemy.id(),
                        battles.len(),
                        camp.scenarios.len(),
                        if done { ", UKOŃCZONA" } else { "" },
                        u.calls,
                        u.failures
                    );
                    results.lock().unwrap().push((ci, enemy, battles, done));
                });
            }
        });

        let results = results.lock().unwrap();
        let stats = |battles: &[SimBattle]| {
            let major = battles.iter().filter(|b| b.outcome == ScenarioOutcome::MajorVictory).count();
            let minor = battles.iter().filter(|b| b.outcome == ScenarioOutcome::MinorVictory).count();
            (battles.len(), major, minor)
        };
        for (ci, camp) in campaigns.iter().enumerate() {
            for &enemy in &enemies {
                if let Some((_, _, battles, done)) = results.iter().find(|r| r.0 == ci && r.1 == enemy) {
                    println!("\n=== {} — gracz: dowódca LLM, wróg: AI {} ===", camp.meta.name, enemy.label());
                    print_campaign(camp, battles, *done);
                }
            }
        }
        println!("\n=== PORÓWNANIE: gracz LLM kontra gracz AI taktyczne (doszła do / wielkie / zwykłe) ===");
        println!("{:<44} {:<10} {:>18} {:>18}", "Kampania", "Wróg", "Gracz LLM", "Gracz taktyczny");
        let mut totals = std::collections::HashMap::new();
        for (ci, camp) in campaigns.iter().enumerate() {
            for &enemy in &enemies {
                let Some((_, _, battles, done)) = results.iter().find(|r| r.0 == ci && r.1 == enemy) else { continue };
                let (base, base_done) = simulate_campaign_with(
                    camp,
                    SimPlayer::Ai(AiKind::Tactical),
                    enemy,
                    true,
                    &crate::ai::llm::LlmConfig::default(),
                    attempts,
                );
                let (l, lm, ln) = stats(battles);
                let (b, bm, bn) = stats(&base);
                println!(
                    "{:<44} {:<10} {:>6} z {:<2} {:>2}/{:<2}{} {:>6} z {:<2} {:>2}/{:<2}{}",
                    camp.meta.name.chars().take(44).collect::<String>(),
                    enemy.id(),
                    l,
                    camp.scenarios.len(),
                    lm,
                    ln,
                    if *done { "✓" } else { " " },
                    b,
                    camp.scenarios.len(),
                    bm,
                    bn,
                    if base_done { "✓" } else { " " }
                );
                let t = totals.entry(enemy.id()).or_insert([0usize; 6]);
                let won = |bs: &[SimBattle]| bs.iter().filter(|x| x.outcome != ScenarioOutcome::Defeat).count();
                t[0] += won(battles);
                t[1] += battles.len();
                t[2] += *done as usize;
                t[3] += won(&base);
                t[4] += base.len();
                t[5] += base_done as usize;
            }
        }
        for &enemy in &enemies {
            if let Some(t) = totals.get(enemy.id()) {
                println!(
                    "Razem, wróg {:<10}: gracz LLM wygrał {} z {} bitew, ukończył {} kampanii | gracz taktyczny wygrał {} z {}, ukończył {}",
                    enemy.id(),
                    t[0],
                    t[1],
                    t[2],
                    t[3],
                    t[4],
                    t[5]
                );
            }
        }
        let u = *cfg.usage.lock().unwrap();
        if matches!(cfg.transport, crate::ai::llm::Transport::Acp(_)) {
            println!(
                "\nZapytania do agenta: {} (nieudane {}); agent ACP nie podaje zużycia tokenów (limity jego planu); czas {:.0} min",
                u.calls,
                u.failures,
                started.elapsed().as_secs_f64() / 60.0
            );
            return;
        }
        // Prices per million tokens: input, output (cache reads 5%, cache writes 125% of input).
        let (pin, pout) = match cfg.model.as_str() {
            "claude-opus-5-5" => (4.0, 20.0),
            "claude-sonnet-5-5" => (2.0, 10.0),
            "claude-haiku-5-5" => (0.10, 0.50),
            _ => (0.0, 0.0),
        };
        let cost = (u.input_tokens as f64 * pin + u.output_tokens as f64 * pout + u.cache_read_tokens as f64 * pin * 0.05
            + u.cache_write_tokens as f64 * pin * 1.25)
            / 1_000_000.0;
        println!(
            "\nZapytania: {} (nieudane {}), tokeny: wejście {}, wyjście {}, z cache {}, zapis cache {}; koszt około ${:.2}; czas {:.0} min",
            u.calls,
            u.failures,
            u.input_tokens,
            u.output_tokens,
            u.cache_read_tokens,
            u.cache_write_tokens,
            cost,
            started.elapsed().as_secs_f64() / 60.0
        );
    }

    #[test]
    #[ignore]
    fn playtest_campaigns_vs_ai() {
        use crate::ai::AiKind;
        let campaigns = load_all_campaigns(Path::new("campaigns")).unwrap();
        let enemies = [AiKind::Basic, AiKind::Tactical];
        let mut summary = Vec::new();
        for camp in &campaigns {
            for enemy in enemies {
                println!("\n=== {} — gracz: AI taktyczne, wróg: AI {} ===", camp.meta.name, enemy.label());
                let attempts = std::env::var("BLITZ_ATTEMPTS").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
                let (battles, completed) = simulate_campaign_with(
                    camp,
                    SimPlayer::Ai(AiKind::Tactical),
                    enemy,
                    true,
                    &crate::ai::llm::LlmConfig::default(),
                    attempts,
                );
                print_campaign(camp, &battles, completed);
                summary.push((camp.meta.name.clone(), camp.scenarios.len(), enemy, battles, completed));
            }
        }
        println!("\n=== PODSUMOWANIE (gracz: AI taktyczne) ===");
        println!("{:<44} {:<10} {:>13} {:>8} {:>7} {:>9} {:>9}", "Kampania", "Wróg", "Doszła do", "Wielkie", "Zwykłe", "Powtórki", "Ukończona");
        for (name, total, enemy, battles, completed) in &summary {
            let major = battles.iter().filter(|b| b.outcome == ScenarioOutcome::MajorVictory).count();
            let minor = battles.iter().filter(|b| b.outcome == ScenarioOutcome::MinorVictory).count();
            let replays: u32 = battles.iter().map(|b| b.attempts - 1).sum();
            println!(
                "{:<44} {:<10} {:>8} z {:<2} {:>8} {:>7} {:>9} {:>9}",
                name.chars().take(44).collect::<String>(),
                enemy.id(),
                battles.len(),
                total,
                major,
                minor,
                replays,
                if *completed { "tak" } else { "nie" }
            );
        }
        for enemy in enemies {
            let runs: Vec<_> = summary.iter().filter(|r| r.2 == enemy).collect();
            let won: usize = runs.iter().map(|r| r.3.iter().filter(|b| b.outcome != ScenarioOutcome::Defeat).count()).sum();
            let played: usize = runs.iter().map(|r| r.3.len()).sum();
            let done = runs.iter().filter(|r| r.4).count();
            println!(
                "Razem, wróg {:<10}: wygrane bitwy {} z {} rozegranych, ukończone kampanie {} z {}",
                enemy.id(),
                won,
                played,
                done,
                runs.len()
            );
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
            is_engineer: false,
            available_from_year: None,
            sprite: Some(sprite),
            figure: None,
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
            theme: None,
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
                intro: String::new(),
                theme: crate::data::CampaignTheme::Land,
                art_era: None,
                player_faction: FactionInfo {
                    id: "p".to_string(),
                    name: "Player".to_string(),
                    short: "PLR".to_string(),
                    color: "blue".to_string(),
                    uniform: None,
                },
                enemy_faction: FactionInfo {
                    id: "e".to_string(),
                    name: "Enemy".to_string(),
                    short: "ENM".to_string(),
                    color: "red".to_string(),
                    uniform: None,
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
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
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
            is_engineer: false,
            available_from_year: None,
            sprite: Some(sprite),
            figure: None,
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
            theme: None,
            deploy_core_army: true,
            map: vec![
                "==========".to_string(),
                "==========".to_string(),
                "==========".to_string(),
            ],
            objectives: vec![
                ObjectiveDef {
                    col: 0,
                    row: 0,
                    name: "HQ".to_string(),
                    owner: "p".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: true,
                    prestige_bonus: 50,
                },
                ObjectiveDef {
                    col: 9,
                    row: 4,
                    name: "Enemy HQ".to_string(),
                    owner: "e".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: false,
                    prestige_bonus: 50,
                },
            ],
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
                intro: String::new(),
                theme: crate::data::CampaignTheme::Land,
                art_era: None,
                player_faction: FactionInfo {
                    id: "p".to_string(),
                    name: "Player".to_string(),
                    short: "PLR".to_string(),
                    color: "blue".to_string(),
                    uniform: None,
                },
                enemy_faction: FactionInfo {
                    id: "e".to_string(),
                    name: "Enemy".to_string(),
                    short: "ENM".to_string(),
                    color: "red".to_string(),
                    uniform: None,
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
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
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

    #[test]
    fn test_panzer_general_attack_then_move_all_unit_types() {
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
                       def: i32,
                       mov: i32,
                       range: i32,
                       spot: i32,
                       sprite: SpriteKind| UnitType {
            id: id.to_string(),
            name: id.to_string(),
            short: id.chars().take(3).collect(),
            faction: faction.to_string(),
            class,
            cost: 100,
            soft_attack: soft,
            hard_attack: soft,
            air_attack: 0,
            defense: def,
            close_defense: def,
            air_defense: None,
            initiative: 8,
            movement: mov,
            range,
            spotting: spot,
            ammo: 6,
            fuel: 0,
            is_hard_target: false,
            can_capture: true,
            aura_bonus: 0,
            is_carrier: false,
            carrier_capable: false,
            is_engineer: false,
            available_from_year: None,
            sprite: Some(sprite),
            figure: None,
            upgrades_to: Vec::new(),
            description: String::new(),
        };

        let unit_list = vec![
            make_ut("p_inf", "p", UnitClass::Infantry, 18, 10, 3, 1, 2, SpriteKind::LineInfantry),
            make_ut("p_recon", "p", UnitClass::Skirmisher, 10, 8, 5, 1, 4, SpriteKind::Skirmisher),
            make_ut("p_art", "p", UnitClass::Artillery, 12, 6, 1, 2, 2, SpriteKind::FieldArtillery),
            make_ut("p_truck", "p", UnitClass::Transport, 0, 1, 6, 1, 2, SpriteKind::TruckTransport),
            make_ut("e_inf", "e", UnitClass::Infantry, 4, 14, 2, 1, 2, SpriteKind::LineInfantry),
        ];
        let mut unit_types = HashMap::new();
        for u in &unit_list {
            unit_types.insert(u.id.clone(), u.clone());
        }

        let scenario = ScenarioDef {
            id: "atm_test".to_string(),
            name: "Attack Then Move Test".to_string(),
            date: "1941".to_string(),
            location: "Test Plain".to_string(),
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
            theme: None,
            deploy_core_army: true,
            map: vec![
                "..........".to_string(),
                "..........".to_string(),
                "..........".to_string(),
                "..........".to_string(),
                "..........".to_string(),
            ],
            objectives: vec![
                ObjectiveDef {
                    col: 0,
                    row: 0,
                    name: "HQ".to_string(),
                    owner: "p".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: true,
                    prestige_bonus: 50,
                },
                ObjectiveDef {
                    col: 9,
                    row: 4,
                    name: "Enemy HQ".to_string(),
                    owner: "e".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: false,
                    prestige_bonus: 50,
                },
            ],
            units: Vec::new(),
            reinforcements: Vec::new(),
        };

        let camp = LoadedCampaign {
            dir: PathBuf::from("."),
            meta: CampaignMeta {
                id: "test_atm".to_string(),
                name: "Test ATM".to_string(),
                era: "Modern".to_string(),
                years: "1941".to_string(),
                description: String::new(),
                intro: String::new(),
                theme: crate::data::CampaignTheme::Land,
                art_era: None,
                player_faction: FactionInfo {
                    id: "p".to_string(),
                    name: "Player".to_string(),
                    short: "PLR".to_string(),
                    color: "blue".to_string(),
                    uniform: None,
                },
                enemy_faction: FactionInfo {
                    id: "e".to_string(),
                    name: "Enemy".to_string(),
                    short: "ENM".to_string(),
                    color: "red".to_string(),
                    uniform: None,
                },
                scenarios: vec!["atm_test".to_string()],
            },
            unit_types,
            unit_list,
            scenarios: vec![scenario],
        };

        let mut gs = GameState::new_with_core(camp, 0, None, Some(500));
        gs.fow_enabled = false;
        gs.deployment_phase = false;

        let push_u = |gs: &mut GameState, type_id: &str, side: Side, pos: Hex, strength: i32, tr: Option<&str>| -> u32 {
            let id = gs.next_unit_id;
            gs.next_unit_id += 1;
            let ut = gs.unit_type(type_id).clone();
            gs.units.push(Unit {
                id,
                type_id: type_id.to_string(),
                name: type_id.to_string(),
                side,
                pos,
                strength,
                ammo: ut.ammo,
                fuel: 0,
                experience: 0,
                entrenchment: 0,
                suppressed: 0,
                has_moved: false,
                movement_left: ut.movement,
                has_attacked: false,
                is_core: false,
                transport_id: tr.map(|s| s.to_string()),
                embarked: false,
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
            });
            id
        };

        let inf_id = push_u(&mut gs, "p_inf", Side::Player, Hex::new(2, 1), 10, Some("p_truck"));
        let sturdy_enemy = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(3, 1), 10, None);
        if let Some(e) = gs.unit_by_id_mut(sturdy_enemy) {
            e.entrenchment = 3;
        }
        let art_id = push_u(&mut gs, "p_art", Side::Player, Hex::new(2, 3), 10, Some("p_truck"));
        let art_target = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(4, 3), 10, None);
        let recon_id = push_u(&mut gs, "p_recon", Side::Player, Hex::new(7, 1), 10, None);
        let recon_target = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(8, 1), 10, None);
        if let Some(e) = gs.unit_by_id_mut(recon_target) {
            e.entrenchment = 3;
        }

        // 1. Infantry attacks a sturdy defender that holds its ground FIRST, then moves/embarks in the same turn
        gs.resolve_combat(inf_id, sturdy_enemy, false).expect("infantry attacks first");
        assert!(gs.unit_by_id(inf_id).unwrap().has_attacked);
        assert!(!gs.unit_by_id(inf_id).unwrap().has_moved, "Attacking an unyielding defender must NOT consume movement");
        let (inf_foot, inf_tr) = gs.reachable_split_for_unit(inf_id);
        assert!(inf_foot.contains_key(&Hex::new(1, 1)), "Infantry can move after attacking");
        assert!(!inf_tr.is_empty(), "Infantry with transport can still embark and move after attacking");
        gs.move_unit(inf_id, Hex::new(1, 1)).expect("infantry moves after attack");
        assert_eq!(gs.unit_by_id(inf_id).unwrap().pos, Hex::new(1, 1));
        assert!(gs.unit_by_id(inf_id).unwrap().has_attacked, "Must not allow second attack after moving");
        // Undo of post-attack move restores position while keeping has_attacked == true
        gs.undo_last_move().expect("undo post-attack move");
        assert_eq!(gs.unit_by_id(inf_id).unwrap().pos, Hex::new(2, 1));
        assert!(gs.unit_by_id(inf_id).unwrap().has_attacked);

        // 2. Towed Artillery fires FIRST -> CANNOT embark into transport, but CAN still move 1 hex on foot!
        gs.resolve_combat(art_id, art_target, false).expect("artillery fires first");
        assert!(gs.unit_by_id(art_id).unwrap().has_attacked);
        assert!(!gs.unit_by_id(art_id).unwrap().has_moved);
        let (art_foot, art_tr) = gs.reachable_split_for_unit(art_id);
        assert!(art_tr.is_empty(), "Towed gun must NOT have transport reach after firing");
        assert!(gs.toggle_embark(art_id).is_err(), "Towed gun must NOT manually embark after firing");
        assert!(art_foot.contains_key(&Hex::new(1, 3)), "Towed gun can still manhandle 1 hex on foot after firing");
        gs.move_unit(art_id, Hex::new(1, 3)).expect("towed gun moves 1 hex on foot after firing");

        // 3. Recon unit attacks FIRST from ZoC, then disengages in multiple hops!
        gs.resolve_combat(recon_id, recon_target, false).expect("recon attacks first");
        assert!(!gs.unit_by_id(recon_id).unwrap().has_moved, "Recon still has full movement after attacking");
        gs.move_unit(recon_id, Hex::new(6, 1)).expect("recon first hop away after attack");
        assert!(!gs.unit_by_id(recon_id).unwrap().has_moved, "Recon keeps remaining movement_left outside ZoC");
        gs.move_unit(recon_id, Hex::new(5, 1)).expect("recon second hop after attack");
        assert_eq!(gs.unit_by_id(recon_id).unwrap().pos, Hex::new(5, 1));
    }

    #[test]
    fn test_advance_after_combat_after_move_and_attack() {
        use crate::data::{
            CampaignMeta, FactionInfo, LoadedCampaign, ObjectiveDef, ScenarioDef, SpriteKind,
            UnitClass, UnitType, Weather,
        };
        use std::collections::HashMap;
        use std::path::PathBuf;

        let make_ut = |id: &str, faction: &str, class: UnitClass, soft: i32, def: i32, mov: i32, range: i32| UnitType {
            id: id.to_string(),
            name: id.to_string(),
            short: id.chars().take(3).collect(),
            faction: faction.to_string(),
            class,
            cost: 100,
            soft_attack: soft,
            hard_attack: soft,
            air_attack: 0,
            defense: def,
            close_defense: def,
            air_defense: None,
            initiative: 10,
            movement: mov,
            range,
            spotting: 3,
            ammo: 6,
            fuel: 0,
            is_hard_target: false,
            can_capture: true,
            aura_bonus: 0,
            is_carrier: false,
            carrier_capable: false,
            is_engineer: false,
            available_from_year: None,
            sprite: Some(SpriteKind::LineInfantry),
            figure: None,
            upgrades_to: Vec::new(),
            description: String::new(),
        };

        let unit_list = vec![
            make_ut("p_inf", "p", UnitClass::Infantry, 22, 12, 3, 1),
            make_ut("e_inf", "e", UnitClass::Infantry, 2, 2, 2, 1),
        ];
        let mut unit_types = HashMap::new();
        for u in &unit_list {
            unit_types.insert(u.id.clone(), u.clone());
        }

        let scenario = ScenarioDef {
            id: "adv_test".to_string(),
            name: "Advance After Combat Test".to_string(),
            date: "1941".to_string(),
            location: "Test".to_string(),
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
            theme: None,
            deploy_core_army: true,
            map: vec!["..........".to_string(); 5],
            objectives: vec![
                ObjectiveDef {
                    col: 3,
                    row: 2,
                    name: "Town".to_string(),
                    owner: "e".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: false,
                    prestige_bonus: 80,
                },
                ObjectiveDef {
                    col: 9,
                    row: 4,
                    name: "Rear".to_string(),
                    owner: "e".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: false,
                    prestige_bonus: 80,
                },
            ],
            units: Vec::new(),
            reinforcements: Vec::new(),
        };

        let camp = LoadedCampaign {
            dir: PathBuf::from("."),
            meta: CampaignMeta {
                id: "test_adv".to_string(),
                name: "Test Adv".to_string(),
                era: "Modern".to_string(),
                years: "1941".to_string(),
                description: String::new(),
                intro: String::new(),
                theme: crate::data::CampaignTheme::Land,
                art_era: None,
                player_faction: FactionInfo {
                    id: "p".to_string(),
                    name: "Player".to_string(),
                    short: "PLR".to_string(),
                    color: "blue".to_string(),
                    uniform: None,
                },
                enemy_faction: FactionInfo {
                    id: "e".to_string(),
                    name: "Enemy".to_string(),
                    short: "ENM".to_string(),
                    color: "red".to_string(),
                    uniform: None,
                },
                scenarios: vec!["adv_test".to_string()],
            },
            unit_types,
            unit_list,
            scenarios: vec![scenario],
        };

        let mut gs = GameState::new_with_core(camp, 0, None, Some(500));
        gs.fow_enabled = false;
        gs.deployment_phase = false;

        let push_u = |gs: &mut GameState, type_id: &str, side: Side, pos: Hex, strength: i32| -> u32 {
            let id = gs.next_unit_id;
            gs.next_unit_id += 1;
            let ut = gs.unit_type(type_id).clone();
            gs.units.push(Unit {
                id,
                type_id: type_id.to_string(),
                name: type_id.to_string(),
                side,
                pos,
                strength,
                ammo: ut.ammo,
                fuel: 0,
                experience: 0,
                entrenchment: 0,
                suppressed: 0,
                has_moved: false,
                movement_left: ut.movement,
                has_attacked: false,
                is_core: false,
                transport_id: None,
                embarked: false,
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
            });
            id
        };

        let inf_id = push_u(&mut gs, "p_inf", Side::Player, Hex::new(1, 2), 10);
        let def_id = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(3, 2), 5);

        // 1. Infantry moves first (has_moved = true), then attacks enemy on objective (3, 2)
        gs.move_unit(inf_id, Hex::new(2, 2)).expect("move into ZoC");
        assert!(gs.unit_by_id(inf_id).unwrap().has_moved);
        gs.resolve_combat(inf_id, def_id, false).expect("close assault");

        // 2. Defender retreated or was destroyed -> (3, 2) is now empty -> pending_advance offered!
        assert!(gs.unit_at_ground(Hex::new(3, 2)).is_none(), "Defender should retreat or be destroyed");
        assert_eq!(gs.pending_advance, Some((inf_id, Hex::new(3, 2))));
        // Optional advance must NOT light up the Move LED as if a new movement action was granted
        assert_eq!(gs.unit_action_flags(gs.unit_by_id(inf_id).unwrap()), (false, false));
        let reach = gs.reachable_for_unit(inf_id);
        assert_eq!(reach.len(), 1);
        assert!(reach.contains_key(&Hex::new(3, 2)));

        // 3. Infantry advances onto the vacated hex and immediately captures the objective!
        gs.move_unit(inf_id, Hex::new(3, 2)).expect("advance into vacated hex");
        assert_eq!(gs.unit_by_id(inf_id).unwrap().pos, Hex::new(3, 2));
        assert_eq!(gs.objectives.get(&Hex::new(3, 2)).and_then(|o| o.owner), Some(Side::Player));
        assert!(gs.pending_advance.is_none());
        assert!(gs.last_move.is_none(), "Post-combat advance must not enable undo-scouting");
    }

    #[test]
    fn test_advance_after_combat_without_prior_move_and_recon_cap() {
        use crate::data::{
            CampaignMeta, FactionInfo, LoadedCampaign, ObjectiveDef, ScenarioDef, SpriteKind,
            UnitClass, UnitType, Weather,
        };
        use std::collections::HashMap;
        use std::path::PathBuf;

        let make_ut = |id: &str, faction: &str, class: UnitClass, soft: i32, def: i32, mov: i32, spot: i32| UnitType {
            id: id.to_string(),
            name: id.to_string(),
            short: id.chars().take(3).collect(),
            faction: faction.to_string(),
            class,
            cost: 100,
            soft_attack: soft,
            hard_attack: soft,
            air_attack: 0,
            defense: def,
            close_defense: def,
            air_defense: None,
            initiative: 10,
            movement: mov,
            range: 1,
            spotting: spot,
            ammo: 6,
            fuel: 0,
            is_hard_target: false,
            can_capture: true,
            aura_bonus: 0,
            is_carrier: false,
            carrier_capable: false,
            is_engineer: false,
            available_from_year: None,
            sprite: Some(SpriteKind::LineInfantry),
            figure: None,
            upgrades_to: Vec::new(),
            description: String::new(),
        };

        let unit_list = vec![
            make_ut("p_inf", "p", UnitClass::Infantry, 22, 12, 3, 2),
            make_ut("p_recon", "p", UnitClass::Skirmisher, 22, 12, 5, 4),
            make_ut("p_truck", "p", UnitClass::Transport, 0, 1, 6, 2),
            make_ut("e_inf", "e", UnitClass::Infantry, 2, 2, 2, 2),
        ];
        let mut unit_types = HashMap::new();
        for u in &unit_list {
            unit_types.insert(u.id.clone(), u.clone());
        }

        let scenario = ScenarioDef {
            id: "adv_nomove".to_string(),
            name: "Advance Without Prior Move".to_string(),
            date: "1941".to_string(),
            location: "Test".to_string(),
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
            theme: None,
            deploy_core_army: true,
            map: vec!["..........".to_string(); 6],
            objectives: vec![
                ObjectiveDef {
                    col: 0,
                    row: 0,
                    name: "HQ".to_string(),
                    owner: "p".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: true,
                    prestige_bonus: 50,
                },
                ObjectiveDef {
                    col: 9,
                    row: 5,
                    name: "Rear".to_string(),
                    owner: "e".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: false,
                    prestige_bonus: 50,
                },
            ],
            units: Vec::new(),
            reinforcements: Vec::new(),
        };

        let camp = LoadedCampaign {
            dir: PathBuf::from("."),
            meta: CampaignMeta {
                id: "test_adv2".to_string(),
                name: "Test Adv 2".to_string(),
                era: "Modern".to_string(),
                years: "1941".to_string(),
                description: String::new(),
                intro: String::new(),
                theme: crate::data::CampaignTheme::Land,
                art_era: None,
                player_faction: FactionInfo {
                    id: "p".to_string(),
                    name: "Player".to_string(),
                    short: "PLR".to_string(),
                    color: "blue".to_string(),
                    uniform: None,
                },
                enemy_faction: FactionInfo {
                    id: "e".to_string(),
                    name: "Enemy".to_string(),
                    short: "ENM".to_string(),
                    color: "red".to_string(),
                    uniform: None,
                },
                scenarios: vec!["adv_nomove".to_string()],
            },
            unit_types,
            unit_list,
            scenarios: vec![scenario],
        };

        let mut gs = GameState::new_with_core(camp, 0, None, Some(500));
        gs.fow_enabled = false;
        gs.deployment_phase = false;

        let push_u = |gs: &mut GameState, type_id: &str, side: Side, pos: Hex, strength: i32, tr: Option<&str>| -> u32 {
            let id = gs.next_unit_id;
            gs.next_unit_id += 1;
            let ut = gs.unit_type(type_id).clone();
            gs.units.push(Unit {
                id,
                type_id: type_id.to_string(),
                name: type_id.to_string(),
                side,
                pos,
                strength,
                ammo: ut.ammo,
                fuel: 0,
                experience: 0,
                entrenchment: 0,
                suppressed: 0,
                has_moved: false,
                movement_left: ut.movement,
                has_attacked: false,
                is_core: false,
                transport_id: tr.map(|s| s.to_string()),
                embarked: false,
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
            });
            id
        };

        // 1. Infantry starts ALREADY adjacent (has_moved == false), attacks, the enemy leaves its hex.
        //    The attacker keeps its unused movement: it may take the vacated hex (and then loses
        //    that movement) or move elsewhere instead.
        let inf_id = push_u(&mut gs, "p_inf", Side::Player, Hex::new(2, 2), 10, Some("p_truck"));
        let enemy_retreats = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(3, 2), 5, None);

        gs.resolve_combat(inf_id, enemy_retreats, false).expect("close assault");
        assert!(gs.unit_at_ground(Hex::new(3, 2)).is_none(), "Enemy should retreat or die");
        assert_eq!(gs.pending_advance, Some((inf_id, Hex::new(3, 2))));
        assert_eq!(gs.pending_overrun, None, "infantry does not overrun");
        assert!(!gs.unit_by_id(inf_id).unwrap().has_moved, "unused movement is kept");
        let reach = gs.reachable_for_unit(inf_id);
        assert_eq!(reach.get(&Hex::new(3, 2)), Some(&0), "the vacated hex is offered at no cost");
        assert!(reach.len() > 1, "the unit may still move elsewhere");

        // Taking the vacated hex uses up the kept movement.
        gs.move_unit(inf_id, Hex::new(3, 2)).expect("advance");
        let inf = gs.unit_by_id(inf_id).unwrap();
        assert_eq!(inf.pos, Hex::new(3, 2));
        assert!(inf.has_moved);
        assert!(inf.has_attacked, "an ordinary advance gives no further attack");
        assert!(gs.reachable_for_unit(inf_id).is_empty());

        // 2. Recon/Skirmisher moves first, forces enemy retreat, and advances into vacated hex:
        //    must NOT regain extra Recon movement after advancing!
        let recon_id = push_u(&mut gs, "p_recon", Side::Player, Hex::new(5, 3), 10, None);
        let enemy2 = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(7, 3), 5, None);
        gs.move_unit(recon_id, Hex::new(6, 3)).expect("recon moves into ZoC");
        assert!(gs.unit_by_id(recon_id).unwrap().has_moved);
        gs.resolve_combat(recon_id, enemy2, false).expect("recon attacks");
        assert_eq!(gs.pending_advance, Some((recon_id, Hex::new(7, 3))));

        gs.move_unit(recon_id, Hex::new(7, 3)).expect("recon advances into vacated hex");
        let recon_after = gs.unit_by_id(recon_id).unwrap();
        assert_eq!(recon_after.pos, Hex::new(7, 3));
        assert!(recon_after.has_moved, "Recon advance after combat must NOT grant a new move");
        assert_eq!(recon_after.movement_left, 0);
        assert!(gs.reachable_for_unit(recon_id).is_empty());

        // 3. Retreat rule: two thirds of the unsuppressed strength lost, unless dug in.
        use super::combat::forces_retreat;
        assert!(forces_retreat(7, 10, 0, false));
        assert!(!forces_retreat(6, 10, 0, false), "less than two thirds: holds");
        assert!(forces_retreat(5, 10, 3, false), "pinned strength does not count");
        assert!(!forces_retreat(9, 10, 0, true), "an entrenched defender holds its ground");

        // 4. Where to: away from the attacker, out of its zone of control, paying movement.
        gs.units.clear();
        let att = push_u(&mut gs, "p_inf", Side::Player, Hex::new(4, 2), 10, None);
        let def = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(5, 2), 10, None);
        let (to, cost) = gs.retreat_destination(def, Hex::new(4, 2)).expect("open ground behind");
        assert!(to.distance(Hex::new(4, 2)) >= 2, "away from the attacker");
        assert!(to.neighbors().iter().all(|&n| gs.unit_at_ground(n).map(|u| u.side != Side::Player).unwrap_or(true)), "out of enemy zones of control");
        assert!((1..=2).contains(&cost));

        // No movement left for the next turn: it cannot retreat (it would surrender).
        gs.unit_by_id_mut(def).unwrap().retreat_spent = 2;
        assert!(gs.retreat_destination(def, Hex::new(4, 2)).is_none());
        gs.unit_by_id_mut(def).unwrap().retreat_spent = 0;

        // Surrounded: every neighbour taken by the attacker's side.
        for n in Hex::new(5, 2).neighbors() {
            if n != Hex::new(4, 2) && gs.unit_at_ground(n).is_none() {
                push_u(&mut gs, "p_inf", Side::Player, n, 10, None);
            }
        }
        assert!(gs.retreat_destination(def, Hex::new(4, 2)).is_none(), "surrounded units surrender");
        let _ = att;

        // 5. Entrenchment: no digging in while an enemy stands next to the unit.
        gs.units.clear();
        let digger = push_u(&mut gs, "p_inf", Side::Player, Hex::new(1, 1), 10, None);
        let lone = push_u(&mut gs, "p_inf", Side::Player, Hex::new(8, 4), 10, None);
        let _foe = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(2, 1), 10, None);
        gs.end_player_turn();
        assert_eq!(gs.unit_by_id(digger).unwrap().entrenchment, 0, "in contact: no digging in");
        assert_eq!(gs.unit_by_id(lone).unwrap().entrenchment, 1, "out of contact: digs in");
        gs.end_enemy_turn();

        // A close assault wears the position down even when it inflicts no losses.
        gs.unit_by_id_mut(lone).unwrap().entrenchment = 1;
        let weak = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(8, 3), 1, None);
        let _ = gs.resolve_combat(weak, lone, false);
        assert_eq!(gs.unit_by_id(lone).unwrap().entrenchment, 0);

        // Movement spent retreating is missing from the unit's next turn, then restored.
        gs.units.clear();
        let mover = push_u(&mut gs, "p_inf", Side::Player, Hex::new(1, 2), 10, None);
        gs.unit_by_id_mut(mover).unwrap().retreat_spent = 2;
        let reach = gs.reachable_for_unit(mover);
        assert!(reach.values().all(|&c| c <= 1), "only 1 of 3 movement points left");
        assert!(!reach.is_empty());
        gs.end_player_turn();
        assert_eq!(gs.unit_by_id(mover).unwrap().retreat_spent, 0, "paid off at the end of its turn");

        // 6. Sea transport: embarking only in a port, sailing, landing on any shore, no fire from
        //    the sea and no attack on the landing turn.
        use crate::data::TerrainType;
        gs.end_enemy_turn();
        gs.units.clear();
        for row in gs.terrain.iter_mut() {
            row[4] = TerrainType::Water;
            row[5] = TerrainType::Water;
        }
        gs.terrain[2][3] = TerrainType::Town;
        let marine = push_u(&mut gs, "p_inf", Side::Player, Hex::new(3, 2), 10, None);
        let inland = push_u(&mut gs, "p_inf", Side::Player, Hex::new(2, 4), 10, None);
        let water = |gs: &GameState, uid: u32| -> Vec<Hex> {
            gs.reachable_for_unit(uid).keys().copied().filter(|&h| gs.terrain_at(h) == TerrainType::Water).collect()
        };
        assert!(water(&gs, inland).is_empty(), "no port, no boats");
        assert!(water(&gs, marine).contains(&Hex::new(4, 2)), "a port offers the water");
        gs.move_unit(marine, Hex::new(4, 2)).expect("embark");
        let m = gs.unit_by_id(marine).unwrap();
        assert!(gs.unit_at_sea(m) && m.has_moved && m.has_attacked, "embarking ends the move");
        let foe = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(3, 1), 10, None);
        gs.end_player_turn();
        gs.end_enemy_turn();
        assert!(gs.attackable_targets(marine).is_empty(), "no fire from the sea");
        let p = gs.preview_combat(foe, marine).expect("a boat can be attacked");
        assert_eq!(p.expected_attacker_loss, 0, "no return fire from the sea");
        let landing = Hex::new(6, 1);
        let cliff = Hex::new(6, 3);
        gs.terrain[3][6] = TerrainType::Hill;
        let reach = gs.reachable_for_unit(marine);
        assert!(reach.contains_key(&landing), "lands on a beach (open shore)");
        assert!(!reach.contains_key(&cliff), "no landing on a hill shore");
        gs.move_unit(marine, landing).expect("land");
        let m = gs.unit_by_id(marine).unwrap();
        assert!(!gs.unit_at_sea(m), "ashore");
        assert!(m.has_moved && m.has_attacked, "no assault on the landing turn");
    }

    #[test]
    fn test_rugged_defense_overrun_heroes_and_engineers() {
        use crate::data::{
            CampaignMeta, CampaignTheme, FactionInfo, LoadedCampaign, ObjectiveDef, ScenarioDef,
            UnitClass, UnitType, Weather,
        };

        let make_ut = |id: &str, faction: &str, class: UnitClass, mov: i32, rng: i32, atk: i32, def: i32, is_eng: bool| UnitType {
            id: id.to_string(),
            name: id.to_string(),
            short: id.chars().take(3).collect(),
            faction: faction.to_string(),
            class,
            sprite: None,
            figure: None,
            cost: 150,
            movement: mov,
            spotting: 2,
            range: rng,
            ammo: 6,
            fuel: 0,
            soft_attack: atk,
            hard_attack: atk,
            air_attack: 0,
            defense: def,
            close_defense: def,
            air_defense: Some(def),
            initiative: 5,
            is_hard_target: class == UnitClass::Armor,
            can_capture: true,
            aura_bonus: 0,
            is_carrier: false,
            carrier_capable: false,
            is_engineer: is_eng,
            available_from_year: None,
            upgrades_to: vec![],
            description: String::new(),
        };

        let unit_list = vec![
            make_ut("p_tank", "p", UnitClass::Armor, 5, 1, 16, 12, false),
            make_ut("p_eng", "p", UnitClass::Infantry, 3, 1, 9, 8, true),
            make_ut("p_art", "p", UnitClass::Artillery, 3, 2, 10, 5, false),
            make_ut("e_inf", "e", UnitClass::Infantry, 3, 1, 6, 7, false),
            make_ut("e_fort", "e", UnitClass::Fortification, 0, 1, 8, 10, false),
        ];
        let mut unit_types = HashMap::new();
        for u in &unit_list {
            unit_types.insert(u.id.clone(), u.clone());
        }

        // Map with a vertical river at col 3 (r) and a fort at (5, 2) (F) and forest at (2, 1) (f)
        let scenario = ScenarioDef {
            id: "pg_adv".to_string(),
            name: "PG Advanced".to_string(),
            date: "1940".to_string(),
            location: "Test".to_string(),
            briefing: String::new(),
            historical_note: String::new(),
            max_turns: 10,
            major_victory_turns: 6,
            player_prestige: 500,
            enemy_prestige: 200,
            prestige_per_turn: 20,
            weather: Weather::Clear,
            weather_changes: false,
            theme: None,
            weather_events: vec![],
            deploy_core_army: true,
            next_on_major: None,
            next_on_minor: None,
            map: vec![
                "...r....".to_string(),
                "..fr....".to_string(),
                "...r.F..".to_string(),
                "...r....".to_string(),
                "...r....".to_string(),
            ],
            objectives: vec![
                ObjectiveDef {
                    col: 1,
                    row: 0,
                    name: "Wioska".to_string(),
                    owner: "e".to_string(),
                    is_victory_hex: false,
                    is_deploy_hex: false,
                    prestige_bonus: 50,
                },
                ObjectiveDef {
                    col: 7,
                    row: 4,
                    name: "Stolica".to_string(),
                    owner: "e".to_string(),
                    is_victory_hex: true,
                    is_deploy_hex: false,
                    prestige_bonus: 100,
                },
            ],
            units: vec![],
            reinforcements: vec![],
        };

        let camp = LoadedCampaign {
            dir: std::path::PathBuf::new(),
            meta: CampaignMeta {
                id: "test_adv".to_string(),
                name: "Test Adv".to_string(),
                era: "Test".to_string(),
                years: "1940".to_string(),
                description: String::new(),
                intro: String::new(),
                theme: CampaignTheme::Land,
                art_era: None,
                player_faction: FactionInfo { id: "p".into(), name: "P".into(), short: "P".into(), color: "blue".into(), uniform: None },
                enemy_faction: FactionInfo { id: "e".into(), name: "E".into(), short: "E".into(), color: "red".into(), uniform: None },
                scenarios: vec!["pg_adv.toml".into()],
            },
            unit_types,
            unit_list,
            scenarios: vec![scenario],
        };

        let mut gs = GameState::new_with_core(camp.clone(), 0, None, Some(500));
        gs.fow_enabled = false;
        gs.deployment_phase = false;

        let push_u = |gs: &mut GameState, type_id: &str, side: Side, pos: Hex, strength: i32, entr: i32| -> u32 {
            let id = gs.next_unit_id;
            gs.next_unit_id += 1;
            let ut = gs.unit_type(type_id).clone();
            gs.units.push(Unit {
                id,
                type_id: type_id.to_string(),
                name: type_id.to_string(),
                side,
                pos,
                strength,
                ammo: ut.ammo,
                fuel: 0,
                experience: 0,
                entrenchment: entr,
                suppressed: 0,
                has_moved: false,
                movement_left: ut.movement,
                has_attacked: false,
                is_core: side == Side::Player,
                transport_id: None,
                embarked: false,
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
            });
            id
        };

        // 1. Rugged Defense & Engineer immunity:
        let tank_id = push_u(&mut gs, "p_tank", Side::Player, Hex::new(1, 1), 10, 0);
        let eng_id = push_u(&mut gs, "p_eng", Side::Player, Hex::new(2, 2), 10, 0);
        let entrenched_e = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(2, 1), 10, 4);

        let tank_prev = gs.preview_combat(tank_id, entrenched_e).unwrap();
        assert!(tank_prev.rugged_defense_chance >= 30, "Armor attacking entrenched infantry in Forest must face high Rugged Defense chance (got {})", tank_prev.rugged_defense_chance);
        assert_eq!(tank_prev.entrenchment, 4);

        let eng_prev = gs.preview_combat(eng_id, entrenched_e).unwrap();
        assert!(eng_prev.engineer_assault);
        assert_eq!(eng_prev.rugged_defense_chance, 0, "Engineers must NEVER trigger Rugged Defense");
        assert_eq!(eng_prev.entrenchment, 0, "Engineers must ignore defender entrenchment");

        // Engineer attack strips -2 entrenchment!
        gs.resolve_combat(eng_id, entrenched_e, false).expect("engineer assault");
        if let Some(d) = gs.unit_by_id(entrenched_e) {
            assert_eq!(d.entrenchment, 2, "Engineer attack should strip -2 entrenchment (4 -> 2)");
        }

        // 2. Bridge Engineering: Artillery normally cannot cross River at (3, 3),
        //    but with a friendly Engineer standing on (3, 3) it can cross to (4, 3)!
        let art_id = push_u(&mut gs, "p_art", Side::Player, Hex::new(2, 3), 10, 0);
        let reach_no_bridge = gs.reachable_for_unit(art_id);
        assert!(!reach_no_bridge.contains_key(&Hex::new(4, 3)), "Artillery cannot cross unbridged River");

        let bridge_eng = push_u(&mut gs, "p_eng", Side::Player, Hex::new(3, 3), 10, 0);
        let _ = bridge_eng;
        let reach_with_bridge = gs.reachable_for_unit(art_id);
        assert!(reach_with_bridge.contains_key(&Hex::new(4, 3)), "Artillery MUST be able to cross River through friendly Engineer pontoon bridge!");

        // 3. Overrun: Armor wipes out a weak enemy on objective (1, 0). It may take the hex: that
        //    captures the objective and grants a second attack, but uses up its unused movement.
        let weak_e = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(1, 0), 2, 0);
        let ov_prev = gs.preview_combat(tank_id, weak_e).unwrap();
        assert!(ov_prev.can_overrun, "Preview should predict Overrun when Armor can wipe out weak enemy");
        gs.resolve_combat(tank_id, weak_e, false).expect("overrun assault");
        let tank = gs.unit_by_id(tank_id).unwrap();
        assert_eq!(tank.pos, Hex::new(1, 1), "the hex is not taken automatically");
        assert!(tank.has_attacked && !tank.has_moved, "until it chooses, the tank has attacked and keeps its move");
        assert_eq!(gs.pending_overrun, Some((tank_id, Hex::new(1, 0))));
        gs.move_unit(tank_id, Hex::new(1, 0)).expect("take the hex");
        let tank = gs.unit_by_id(tank_id).unwrap();
        assert_eq!(tank.pos, Hex::new(1, 0));
        assert!(tank.has_overrun, "has_overrun flag must be set");
        assert!(!tank.has_attacked, "Overrun must grant a bonus follow-up attack");
        assert!(tank.has_moved && tank.movement_left == 0, "taking the hex uses up the kept movement");
        assert_eq!(gs.objectives.get(&Hex::new(1, 0)).and_then(|o| o.owner), Some(Side::Player), "Overrun must capture objective");

        // 4. Field Heroes: bonuses apply to stats, range, movement, and persist across Core Army & Save/Load!
        if let Some(a) = gs.unit_by_id_mut(art_id) {
            a.heroes.push(HeroKind::Range);
            a.heroes.push(HeroKind::Attack);
            a.heroes.push(HeroKind::Movement);
        }
        // Enemy at distance 3 from art (2, 3) -> (5, 3): normally out of range (2), now IN range (3)!
        let far_e = push_u(&mut gs, "e_fort", Side::Enemy, Hex::new(5, 3), 10, 0);
        assert!(gs.attackable_targets(art_id).contains(&far_e), "Range Hero (+1) must allow Artillery to fire at distance 3");

        let core = gs.extract_core_army();
        let saved_art = core.iter().find(|c| c.type_id == "p_art").expect("core artillery extracted");
        assert_eq!(saved_art.heroes, vec![HeroKind::Range, HeroKind::Attack, HeroKind::Movement]);

        let next_gs = GameState::new_with_core(camp, 0, Some(&core), Some(500));
        let redeployed_art = next_gs.units.iter().find(|u| u.type_id == "p_art").expect("core artillery redeployed");
        assert_eq!(redeployed_art.heroes, vec![HeroKind::Range, HeroKind::Attack, HeroKind::Movement]);
        assert_eq!(redeployed_art.movement_left, 4, "Movement Hero (+1) must increase initial movement_left from 3 to 4");
    }

    /// Regression tests for code-review fixes: aircraft reinforcement only over a friendly airfield,
    /// battlefield upgrade to a non-transportable class drops the organic transport and re-bases fuel,
    /// and the Overrun preview requires the same >= 4 surviving strength as the real resolution.
    #[test]
    fn test_review_fixes_air_reinforce_upgrade_transport_and_overrun_preview() {
        use crate::data::{
            CampaignMeta, FactionInfo, LoadedCampaign, ObjectiveDef, ScenarioDef, SpriteKind,
            UnitClass, UnitType, Weather,
        };
        use std::collections::HashMap;
        use std::path::PathBuf;

        let make_ut = |id: &str, faction: &str, class: UnitClass, mov: i32, fuel: i32, sprite: SpriteKind| UnitType {
            id: id.to_string(),
            name: id.to_string(),
            short: id.chars().take(3).collect(),
            faction: faction.to_string(),
            class,
            cost: 100,
            soft_attack: 10,
            hard_attack: 8,
            air_attack: 0,
            defense: 6,
            close_defense: 6,
            air_defense: None,
            initiative: 5,
            movement: mov,
            range: 1,
            spotting: 3,
            ammo: 6,
            fuel,
            is_hard_target: class == UnitClass::Armor,
            can_capture: true,
            aura_bonus: 0,
            is_carrier: false,
            carrier_capable: false,
            is_engineer: false,
            available_from_year: None,
            sprite: Some(sprite),
            figure: None,
            upgrades_to: if id == "p_inf" { vec!["p_tank".to_string()] } else { Vec::new() },
            description: String::new(),
        };
        let unit_list = vec![
            make_ut("p_inf", "p", UnitClass::Infantry, 3, 0, SpriteKind::LineInfantry),
            make_ut("p_tank", "p", UnitClass::Armor, 4, 20, SpriteKind::Tank),
            make_ut("p_truck", "p", UnitClass::Transport, 6, 10, SpriteKind::TruckTransport),
            make_ut("p_fighter", "p", UnitClass::AirFighter, 6, 30, SpriteKind::FighterPlane),
            make_ut("e_inf", "e", UnitClass::Infantry, 3, 0, SpriteKind::LineInfantry),
        ];
        let unit_types: HashMap<String, UnitType> =
            unit_list.iter().map(|u| (u.id.clone(), u.clone())).collect();
        let faction = |id: &str| FactionInfo {
            id: id.to_string(),
            name: id.to_string(),
            short: id.to_string(),
            color: "blue".to_string(),
            uniform: None,
        };
        let scenario = ScenarioDef {
            id: "review".to_string(),
            name: "Review".to_string(),
            date: "1941".to_string(),
            location: "Test".to_string(),
            briefing: String::new(),
            historical_note: String::new(),
            max_turns: 10,
            major_victory_turns: 6,
            player_prestige: 2000,
            enemy_prestige: 0,
            prestige_per_turn: 0,
            weather: Weather::Clear,
            weather_changes: false,
            weather_events: Vec::new(),
            next_on_major: None,
            next_on_minor: None,
            theme: None,
            deploy_core_army: true,
            map: vec!["A.......".to_string(), "........".to_string(), "........".to_string()],
            objectives: vec![ObjectiveDef {
                col: 3,
                row: 1,
                name: "HQ".to_string(),
                owner: "p".to_string(),
                is_victory_hex: false,
                is_deploy_hex: true,
                prestige_bonus: 0,
            }],
            units: Vec::new(),
            reinforcements: Vec::new(),
        };
        let camp = LoadedCampaign {
            dir: PathBuf::from("."),
            meta: CampaignMeta {
                id: "review".to_string(),
                name: "Review".to_string(),
                era: String::new(),
                years: "1941".to_string(),
                description: String::new(),
                intro: String::new(),
                theme: crate::data::CampaignTheme::Land,
                art_era: None,
                player_faction: faction("p"),
                enemy_faction: faction("e"),
                scenarios: vec!["review".to_string()],
            },
            unit_types,
            unit_list,
            scenarios: vec![scenario],
        };
        let mut gs = GameState::new_with_core(camp, 0, None, Some(2000));
        gs.fow_enabled = false;

        let push_u = |gs: &mut GameState, type_id: &str, side: Side, pos: Hex, strength: i32, tr: Option<&str>| -> u32 {
            let id = gs.next_unit_id;
            gs.next_unit_id += 1;
            let ut = gs.unit_type(type_id).clone();
            gs.units.push(Unit {
                id,
                type_id: type_id.to_string(),
                side,
                name: type_id.to_string(),
                pos,
                strength,
                ammo: ut.ammo,
                experience: 0,
                entrenchment: 0,
                has_moved: false,
                has_attacked: false,
                suppressed: 0,
                is_core: side == Side::Player,
                movement_left: ut.movement,
                fuel: 5,
                transport_id: tr.map(|s| s.to_string()),
                embarked: false,
                heroes: Vec::new(),
                has_overrun: false,
                retreat_spent: 0,
            });
            id
        };

        // 1. Aircraft cannot be reinforced in mid-air, but can over a friendly (uncontested) airfield.
        let fighter_away = push_u(&mut gs, "p_fighter", Side::Player, Hex::new(6, 2), 5, None);
        assert!(gs.reinforce_unit(fighter_away, false).is_err());
        let fighter_home = push_u(&mut gs, "p_fighter", Side::Player, Hex::new(0, 0), 5, None);
        assert!(gs.reinforce_unit(fighter_home, false).is_ok());
        assert_eq!(gs.unit_by_id(fighter_home).unwrap().strength, 10);

        // 2. Upgrading truck-borne infantry into armor drops the trucks and re-bases fuel to the tank's tank.
        let inf = push_u(&mut gs, "p_inf", Side::Player, Hex::new(3, 2), 10, Some("p_truck"));
        gs.upgrade_unit(inf, "p_tank").expect("upgrade next to own deploy hex");
        let u = gs.unit_by_id(inf).unwrap();
        assert_eq!(u.type_id, "p_tank");
        assert_eq!(u.transport_id, None);
        assert!(!u.embarked);
        assert_eq!(u.fuel, 20);

        // 3. Overrun preview is offered when the tank is expected to destroy the defender, and a
        //    tank that already overran this turn cannot do it again.
        let weak_tank = push_u(&mut gs, "p_tank", Side::Player, Hex::new(5, 0), 3, None);
        let victim = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(6, 0), 1, None);
        let preview = gs.preview_combat(weak_tank, victim).expect("adjacent attack");
        assert!(preview.expected_defender_loss >= 1);
        assert!(preview.can_overrun);
        gs.unit_by_id_mut(weak_tank).unwrap().has_overrun = true;
        assert!(!gs.preview_combat(weak_tank, victim).unwrap().can_overrun, "once per turn");

        // 4. Undo [z] is blocked after a move that revealed a previously hidden enemy (Fog of War),
        //    but still works for a move that revealed nothing new.
        gs.units.clear();
        gs.fow_enabled = true;
        let scout = push_u(&mut gs, "p_inf", Side::Player, Hex::new(0, 2), 10, None);
        let hidden = push_u(&mut gs, "e_inf", Side::Enemy, Hex::new(6, 2), 10, None);
        gs.recompute_visibility();
        assert!(!gs.is_visible_to_player(Hex::new(6, 2)), "enemy must start hidden");

        gs.move_unit(scout, Hex::new(1, 2)).expect("short move");
        assert!(!gs.is_visible_to_player(Hex::new(6, 2)));
        gs.undo_last_move().expect("a move that revealed nothing can be undone");

        gs.move_unit(scout, Hex::new(3, 2)).expect("scouting move");
        assert!(gs.is_visible_to_player(gs.unit_by_id(hidden).unwrap().pos), "enemy now spotted");
        assert!(gs.last_move.is_none());
        assert!(gs.undo_last_move().is_err(), "undo after revealing an enemy must be impossible");
        assert_eq!(gs.unit_by_id(scout).unwrap().pos, Hex::new(3, 2));
    }
