use super::*;

impl App {
    pub(super) fn handle_hq_key(&mut self, key: KeyEvent) {
        match self.hq_mode {
            HqMode::Roster => match key.code {
                KeyCode::Char('q') => {
                    self.confirm_dialog = Some(ConfirmAction::LeaveScenario);
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.hq_unit_idx = self.hq_unit_idx.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if let Some(p) = &self.progress {
                        if self.hq_unit_idx + 1 < p.core_army.len() {
                            self.hq_unit_idx += 1;
                        }
                    }
                }
                KeyCode::Char('r') => self.hq_reinforce(false),
                KeyCode::Char('e') => self.hq_reinforce(true),
                KeyCode::Char('o') => self.hq_overstrength(),
                KeyCode::Char('u') => {
                    let has_upgrades = self.hq_current_upgrade_options().is_empty();
                    if has_upgrades {
                        self.status_message =
                            Some("Ta jednostka nie ma dalszych ścieżek ulepszeń.".to_string());
                    } else {
                        self.hq_sub_idx = 0;
                        self.hq_mode = HqMode::Upgrade;
                    }
                }
                KeyCode::Char('m') => {
                    if self.hq_transport_options().is_empty() {
                        self.status_message = Some(
                            "Brak dostępnego transportu organicznego dla tej jednostki.".to_string(),
                        );
                    } else {
                        self.hq_sub_idx = 0;
                        self.hq_mode = HqMode::Transport;
                    }
                }
                KeyCode::Char('p') => {
                    if self
                        .progress
                        .as_ref()
                        .map(|p| p.core_army.len() >= MAX_CORE_UNITS)
                        .unwrap_or(true)
                    {
                        self.status_message = Some(format!(
                            "Osiągnięto limit armii rdzeniowej ({} jednostek).",
                            MAX_CORE_UNITS
                        ));
                    } else {
                        self.hq_sub_idx = 0;
                        self.hq_mode = HqMode::Purchase;
                    }
                }
                KeyCode::Char('x') => {
                    if self.progress.as_ref().map(|p| p.core_army.len() <= 1).unwrap_or(true) {
                        self.status_message = Some("Nie możesz rozwiązać ostatniego oddziału.".to_string());
                    } else {
                        self.confirm_dialog = Some(ConfirmAction::DisbandUnit);
                    }
                }
                KeyCode::Char('?') => self.open_help(),
                KeyCode::F(5) | KeyCode::Char('S') => self.save_current_game(),
                KeyCode::F(9) | KeyCode::Char('L') => self.load_saved_game(),
                KeyCode::Enter | KeyCode::Char(' ') => {
                    self.screen = Screen::Briefing;
                }
                _ => {}
            },
            HqMode::Upgrade => match key.code {
                KeyCode::Esc | KeyCode::Char('u') => self.hq_mode = HqMode::Roster,
                KeyCode::Up | KeyCode::Char('k') => {
                    self.hq_sub_idx = self.hq_sub_idx.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.hq_sub_idx += 1;
                    self.clamp_hq_sub_idx();
                }
                KeyCode::Enter | KeyCode::Char(' ') => self.hq_confirm_upgrade(),
                _ => {}
            },
            HqMode::Purchase => match key.code {
                KeyCode::Esc | KeyCode::Char('p') => self.hq_mode = HqMode::Roster,
                KeyCode::Up | KeyCode::Char('k') => {
                    self.hq_sub_idx = self.hq_sub_idx.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.hq_sub_idx += 1;
                    self.clamp_hq_sub_idx();
                }
                KeyCode::Enter | KeyCode::Char(' ') => self.hq_confirm_purchase(),
                _ => {}
            },
            HqMode::Transport => match key.code {
                KeyCode::Esc | KeyCode::Char('m') => self.hq_mode = HqMode::Roster,
                KeyCode::Up | KeyCode::Char('k') => {
                    self.hq_sub_idx = self.hq_sub_idx.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.hq_sub_idx += 1;
                    self.clamp_hq_sub_idx();
                }
                KeyCode::Enter | KeyCode::Char(' ') => self.hq_confirm_transport(),
                _ => {}
            },
        }
    }

    /// Left click in the HQ: a roster row selects that unit (leaving any picker), a picker row
    /// selects that option, and a click on the option already selected confirms it.
    pub(super) fn handle_hq_click(&mut self, col: u16, row: u16) -> bool {
        if let Some(i) = self.roster_list.get().and_then(|l| l.item_at(col, row)) {
            let n = self.progress.as_ref().map(|p| p.core_army.len()).unwrap_or(0);
            if i < n {
                self.hq_unit_idx = i;
                self.hq_mode = HqMode::Roster;
                return true;
            }
            return false;
        }
        if self.hq_mode == HqMode::Roster {
            return false;
        }
        let Some(i) = self.pick_list.get().and_then(|l| l.item_at(col, row)) else {
            return false;
        };
        let len = match self.hq_mode {
            HqMode::Upgrade => self.hq_current_upgrade_options().len(),
            HqMode::Purchase => self.hq_purchasable_units().len(),
            HqMode::Transport => self.hq_transport_options().len(),
            HqMode::Roster => 0,
        };
        if i >= len {
            return false;
        }
        if i == self.hq_sub_idx {
            match self.hq_mode {
                HqMode::Upgrade => self.hq_confirm_upgrade(),
                HqMode::Purchase => self.hq_confirm_purchase(),
                HqMode::Transport => self.hq_confirm_transport(),
                HqMode::Roster => {}
            }
        } else {
            self.hq_sub_idx = i;
        }
        true
    }

    pub(super) fn clamp_hq_sub_idx(&mut self) {
        let len = match self.hq_mode {
            HqMode::Upgrade => self.hq_current_upgrade_options().len(),
            HqMode::Purchase => self.hq_purchasable_units().len(),
            HqMode::Transport => self.hq_transport_options().len(),
            HqMode::Roster => 0,
        };
        if len == 0 {
            self.hq_sub_idx = 0;
        } else if self.hq_sub_idx >= len {
            self.hq_sub_idx = len - 1;
        }
    }

    pub fn hq_current_upgrade_options(&self) -> Vec<(String, String, i32)> {
        let (Some(prog), Some(camp)) = (&self.progress, self.current_campaign()) else {
            return Vec::new();
        };
        let Some(cu) = prog.core_army.get(self.hq_unit_idx) else {
            return Vec::new();
        };
        let Some(from) = camp.unit_types.get(&cu.type_id) else {
            return Vec::new();
        };
        let next_year = camp.scenarios.get(prog.scenario_idx).and_then(|s| s.year());
        from.upgrades_to
            .iter()
            .filter_map(|tid| {
                let to = camp.unit_types.get(tid)?;
                if !to.is_available_in_year(next_year) {
                    return None;
                }
                Some((to.id.clone(), to.name.clone(), upgrade_cost(from, to)))
            })
            .collect()
    }

    pub fn hq_purchasable_units(&self) -> Vec<(String, String, i32)> {
        let Some(camp) = self.current_campaign() else {
            return Vec::new();
        };
        let next_year = self
            .progress
            .as_ref()
            .and_then(|p| camp.scenarios.get(p.scenario_idx))
            .and_then(|s| s.year());
        let fid = &camp.meta.player_faction.id;
        camp.unit_list
            .iter()
            .filter(|ut| {
                (ut.faction == *fid || ut.faction == "any")
                    && ut.cost > 0
                    && !ut.is_transport()
                    && ut.is_available_in_year(next_year)
            })
            .map(|ut| (ut.id.clone(), ut.name.clone(), ut.cost))
            .collect()
    }

    pub fn hq_transport_options(&self) -> Vec<(String, String, i32)> {
        let (Some(prog), Some(camp)) = (&self.progress, self.current_campaign()) else {
            return Vec::new();
        };
        let Some(cu) = prog.core_army.get(self.hq_unit_idx) else {
            return Vec::new();
        };
        let Some(base_ut) = camp.unit_types.get(&cu.type_id) else {
            return Vec::new();
        };
        if !base_ut.can_have_transport() {
            return Vec::new();
        }
        let next_year = camp.scenarios.get(prog.scenario_idx).and_then(|s| s.year());
        let fid = &camp.meta.player_faction.id;
        let old_tr_cost = cu
            .transport_id
            .as_deref()
            .and_then(|id| camp.unit_types.get(id))
            .map(|t| t.cost)
            .unwrap_or(0);
        camp.unit_list
            .iter()
            .filter(|ut| {
                ut.is_transport()
                    && ut.cost > 0
                    && (ut.faction == *fid || ut.faction == "any")
                    && cu.transport_id.as_deref() != Some(ut.id.as_str())
                    && ut.is_available_in_year(next_year)
            })
            .map(|tr| {
                let cost = if old_tr_cost > 0 {
                    (tr.cost - old_tr_cost / 2).max(20)
                } else {
                    tr.cost
                };
                (tr.id.clone(), tr.name.clone(), cost)
            })
            .collect()
    }

    fn hq_confirm_transport(&mut self) {
        let opts = self.hq_transport_options();
        let Some((tr_id, tr_name, cost)) = opts.get(self.hq_sub_idx).cloned() else {
            self.hq_mode = HqMode::Roster;
            return;
        };
        let Some(prog) = self.progress.as_mut() else {
            return;
        };
        if prog.prestige < cost {
            self.status_message = Some(format!("Za mało prestiżu (wymagane: {}).", cost));
            return;
        }
        if let Some(cu) = prog.core_army.get_mut(self.hq_unit_idx) {
            prog.prestige -= cost;
            cu.transport_id = Some(tr_id);
            self.status_message = Some(format!(
                "{}: przydzielono transport {} (-{} prestiżu)!",
                cu.name, tr_name, cost
            ));
        }
        self.hq_mode = HqMode::Roster;
    }

    fn hq_reinforce(&mut self, elite: bool) {
        let Some(camp) = self.current_campaign().cloned() else {
            return;
        };
        let Some(prog) = self.progress.as_mut() else {
            return;
        };
        let Some(cu) = prog.core_army.get_mut(self.hq_unit_idx) else {
            return;
        };
        let missing = 10 - cu.strength;
        if missing <= 0 {
            self.status_message = Some("Jednostka ma już pełny stan (10/10).".to_string());
            return;
        }
        let unit_cost = camp.unit_types.get(&cu.type_id).map(|u| u.cost).unwrap_or(100);
        let base = ((unit_cost * missing) as f64 / 10.0).ceil() as i32;
        let cost = if elite { (base * 3) / 2 } else { base }.max(10);
        if prog.prestige < cost {
            self.status_message = Some(format!("Za mało prestiżu (wymagane: {}).", cost));
            return;
        }
        prog.prestige -= cost;
        let old_str = cu.strength;
        cu.strength = 10;
        if !elite {
            cu.experience = (cu.experience * old_str) / 10;
        }
        self.status_message = Some(format!(
            "Uzupełniono {} (-{} prestiżu).",
            cu.name, cost
        ));
    }

    fn hq_overstrength(&mut self) {
        let Some(camp) = self.current_campaign().cloned() else {
            return;
        };
        let Some(prog) = self.progress.as_mut() else {
            return;
        };
        let Some(cu) = prog.core_army.get_mut(self.hq_unit_idx) else {
            return;
        };
        if cu.strength < 10 {
            self.status_message =
                Some("Najpierw uzupełnij jednostkę do 10/10 (klawisz r lub e).".to_string());
            return;
        }
        let max_os = cu.max_overstrength();
        if cu.stars() == 0 {
            self.status_message =
                Some("Przepełnienie (Overstrength) wymaga min. 1★ doświadczenia (100 PD).".to_string());
            return;
        }
        if cu.strength >= max_os {
            self.status_message = Some(format!(
                "Osiągnięto limit przepełnienia ({}/{}) dla {}★ doświadczenia.",
                cu.strength,
                max_os,
                cu.stars()
            ));
            return;
        }
        let Some(ut) = camp.unit_types.get(&cu.type_id) else {
            return;
        };
        let cost = overstrength_step_cost(ut);
        if prog.prestige < cost {
            self.status_message = Some(format!("Za mało prestiżu (wymagane: {}).", cost));
            return;
        }
        prog.prestige -= cost;
        cu.strength += 1;
        self.status_message = Some(format!(
            "Przepełniono {} do {}/{} (-{} prestiżu)!",
            cu.name, cu.strength, max_os, cost
        ));
    }

    fn hq_confirm_upgrade(&mut self) {
        let opts = self.hq_current_upgrade_options();
        let Some((target_id, target_name, cost)) = opts.get(self.hq_sub_idx).cloned() else {
            self.hq_mode = HqMode::Roster;
            return;
        };
        let Some(prog) = self.progress.as_mut() else {
            return;
        };
        if prog.prestige < cost {
            self.status_message = Some(format!("Za mało prestiżu (wymagane: {}).", cost));
            return;
        }
        let keeps_transport = self
            .campaigns
            .get(prog.campaign_idx)
            .and_then(|c| c.unit_types.get(&target_id))
            .map(|t| t.can_have_transport())
            .unwrap_or(false);
        if let Some(cu) = prog.core_army.get_mut(self.hq_unit_idx) {
            prog.prestige -= cost;
            cu.type_id = target_id;
            if !keeps_transport {
                cu.transport_id = None;
            }
            self.status_message = Some(format!(
                "{} przezbrojono na {} (-{} prestiżu)!",
                cu.name, target_name, cost
            ));
        }
        self.hq_mode = HqMode::Roster;
    }

    fn hq_confirm_purchase(&mut self) {
        let list = self.hq_purchasable_units();
        let Some((tid, name, cost)) = list.get(self.hq_sub_idx).cloned() else {
            self.hq_mode = HqMode::Roster;
            return;
        };
        let Some(prog) = self.progress.as_mut() else {
            return;
        };
        if prog.core_army.len() >= MAX_CORE_UNITS {
            self.status_message = Some("Osiągnięto maksymalny rozmiar armii.".to_string());
            self.hq_mode = HqMode::Roster;
            return;
        }
        if prog.prestige < cost {
            self.status_message = Some(format!("Za mało prestiżu (koszt: {}).", cost));
            return;
        }
        prog.prestige -= cost;
        let num = prog.next_recruit_num;
        prog.next_recruit_num += 1;
        prog.core_army.push(CoreUnit {
            type_id: tid,
            name: format!("{} (Nowy #{})", name, num),
            strength: 10,
            experience: 0,
            transport_id: None,
            heroes: Vec::new(),
        });
        self.hq_unit_idx = prog.core_army.len() - 1;
        self.status_message = Some(format!("Zwerbowano {} (-{} prestiżu).", name, cost));
        self.hq_mode = HqMode::Roster;
    }

    pub(super) fn hq_disband(&mut self) {
        let Some(camp) = self.current_campaign().cloned() else {
            return;
        };
        let Some(prog) = self.progress.as_mut() else {
            return;
        };
        if prog.core_army.len() <= 1 {
            self.status_message = Some("Nie możesz rozwiązać ostatniej jednostki!".to_string());
            return;
        }
        if self.hq_unit_idx < prog.core_army.len() {
            let removed = prog.core_army.remove(self.hq_unit_idx);
            let refund = camp
                .unit_types
                .get(&removed.type_id)
                .map(|u| (u.cost * 3) / 10)
                .unwrap_or(30);
            prog.prestige += refund;
            if self.hq_unit_idx >= prog.core_army.len() {
                self.hq_unit_idx = prog.core_army.len().saturating_sub(1);
            }
            self.status_message = Some(format!(
                "Rozwiązano {} (+{} prestiżu).",
                removed.name, refund
            ));
        }
    }

}
