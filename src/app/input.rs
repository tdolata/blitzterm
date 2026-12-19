use super::*;

impl App {
    pub fn handle_key(&mut self, key: KeyEvent) {
        self.status_message = None;

        if self.debug_preview.is_some() && key.code == KeyCode::F(12) {
            self.debug_next_window();
            return;
        }

        // Confirmation dialog intercepts all keys first
        if let Some(action) = self.confirm_dialog {
            match key.code {
                // Only Enter (or a click on its key) confirms: letter keys such as t (end turn) are
                // pressed out of habit and must never confirm a destructive action by accident.
                KeyCode::Enter => {
                    self.confirm_dialog = None;
                    match action {
                        ConfirmAction::QuitApp => self.should_quit = true,
                        ConfirmAction::LeaveScenario => {
                            self.clear_ai_animation();
                            self.clear_selection();
                            self.go_to_main_menu();
                        }
                        ConfirmAction::DisbandUnit => self.hq_disband(),
                        ConfirmAction::LoadGame => {
                            self.clear_ai_animation();
                            self.load_saved_game();
                        }
                    }
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.confirm_dialog = None;
                }
                _ => {}
            }
            return;
        }

        // Global Ctrl+Q: on MainMenu asks to quit the app; from any scenario/campaign screen asks to return to MainMenu
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('q') | KeyCode::Char('Q'))
        {
            self.confirm_dialog = Some(if self.screen == Screen::MainMenu {
                ConfirmAction::QuitApp
            } else {
                ConfirmAction::LeaveScenario
            });
            return;
        }

        match self.screen {
            Screen::MainMenu => self.handle_menu_key(key),
            Screen::CampaignHQ => self.handle_hq_key(key),
            Screen::Briefing => self.handle_briefing_key(key),
            Screen::CampaignSetup => self.handle_setup_key(key),
            Screen::Playing => {
                self.handle_playing_key(key);
                self.gfx_cursor = Some(self.cursor);
            }
            Screen::PurchaseModal => self.handle_purchase_key(key),
            Screen::UpgradeModal => self.handle_upgrade_key(key),
            Screen::HelpModal => {
                let page = (self.help_scroll_max.get() as i32).max(1);
                let view = 10;
                match key.code {
                    KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => self.close_help(),
                    KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
                        self.set_help_page(self.help_page + 1);
                    }
                    KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => {
                        self.set_help_page(self.help_page + HELP_CHAPTERS - 1);
                    }
                    KeyCode::Char(c @ '1'..='7') => self.set_help_page((c as u8 - b'1') as usize),
                    KeyCode::Down | KeyCode::Char('j') => self.scroll_help(1),
                    KeyCode::Up | KeyCode::Char('k') => self.scroll_help(-1),
                    KeyCode::PageDown | KeyCode::Char(' ') => self.scroll_help(view),
                    KeyCode::PageUp => self.scroll_help(-view),
                    KeyCode::Home => self.scroll_help(-page),
                    KeyCode::End => self.scroll_help(page),
                    // Enter reads on: scroll a screenful, then move to the next chapter.
                    KeyCode::Enter => {
                        if self.help_scroll < self.help_scroll_max.get() {
                            self.scroll_help(view);
                        } else {
                            self.set_help_page(self.help_page + 1);
                        }
                    }
                    _ => {}
                }
            }
            Screen::ScenarioEnd => self.handle_end_key(key),
        }
    }

    /// Returns true if the mouse event changed UI state and requires a redraw.
    pub fn handle_mouse(&mut self, mouse: MouseEvent) -> bool {
        // Keycaps on the topmost sheet are buttons: a click presses their key.
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
            if let Some(code) = self.button_at(mouse.column, mouse.row) {
                self.handle_key(KeyEvent::from(code));
                return true;
            }
        }
        if self.confirm_dialog.is_some() {
            if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                self.confirm_dialog = None;
                return true;
            }
            return false;
        }
        if matches!(mouse.kind, MouseEventKind::Moved) && self.screen != Screen::Playing {
            return false;
        }
        match self.screen {
            Screen::Playing => self.handle_playing_mouse(mouse),
            Screen::MainMenu => match mouse.kind {
                MouseEventKind::ScrollUp => {
                    self.selected_campaign = self.selected_campaign.saturating_sub(1);
                    true
                }
                MouseEventKind::ScrollDown => {
                    if self.selected_campaign + 1 < self.campaigns.len() {
                        self.selected_campaign += 1;
                    }
                    true
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    let r = self.menu_load_rect;
                    let clicked_load = r.width > 0
                        && mouse.column >= r.x
                        && mouse.column < r.x + r.width
                        && mouse.row >= r.y
                        && mouse.row < r.y + r.height;
                    if clicked_load {
                        if self.save_summary.is_some() {
                            self.load_saved_game();
                        } else {
                            self.status_message = Some(
                                "Brak zapisanej gry — zapisz grę klawiszem F5 lub Shift+S."
                                    .to_string(),
                            );
                        }
                        return true;
                    }
                    // A campaign on the timeline: first click selects it, a click on the selected one starts it.
                    match self.pick_list.get().and_then(|l| l.item_at(mouse.column, mouse.row)) {
                        Some(i) if i < self.campaigns.len() => {
                            if i == self.selected_campaign {
                                self.open_campaign_setup(i);
                            } else {
                                self.selected_campaign = i;
                                self.selected_scenario = 0;
                            }
                            true
                        }
                        _ => false,
                    }
                }
                _ => false,
            },
            // The briefing starts the battle only from its keycap (handled above), never from a stray click.
            Screen::Briefing => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.handle_briefing_key(KeyEvent::from(KeyCode::Esc));
                    true
                } else {
                    false
                }
            }
            Screen::HelpModal => match mouse.kind {
                MouseEventKind::ScrollDown => {
                    self.scroll_help(3);
                    true
                }
                MouseEventKind::ScrollUp => {
                    self.scroll_help(-3);
                    true
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    match self.pick_list.get().and_then(|l| l.item_at(mouse.column, mouse.row)) {
                        Some(ch) if ch < HELP_CHAPTERS => {
                            self.set_help_page(ch);
                            true
                        }
                        _ => false,
                    }
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.close_help();
                    true
                }
                _ => false,
            },
            Screen::PurchaseModal => match mouse.kind {
                MouseEventKind::ScrollUp => {
                    self.purchase_index = self.purchase_index.saturating_sub(1);
                    true
                }
                MouseEventKind::ScrollDown => {
                    if let Some(g) = &self.game {
                        let count = g.purchasable_units(Side::Player).len();
                        if self.purchase_index + 1 < count {
                            self.purchase_index += 1;
                        }
                    }
                    true
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    let Some(i) = self.pick_list.get().and_then(|l| l.item_at(mouse.column, mouse.row)) else {
                        return false;
                    };
                    let count = self.game.as_ref().map(|g| g.purchasable_units(Side::Player).len()).unwrap_or(0);
                    if i >= count {
                        return false;
                    }
                    if i == self.purchase_index {
                        self.handle_purchase_key(KeyEvent::from(KeyCode::Enter));
                    } else {
                        self.purchase_index = i;
                    }
                    true
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.screen = Screen::Playing;
                    true
                }
                _ => false,
            },
            Screen::UpgradeModal => match mouse.kind {
                MouseEventKind::ScrollUp => {
                    self.upgrade_index = self.upgrade_index.saturating_sub(1);
                    true
                }
                MouseEventKind::ScrollDown => {
                    if let (Some(g), Some(uid)) = (&self.game, self.upgrade_unit_id) {
                        let count = g.upgrade_options(uid).len();
                        if self.upgrade_index + 1 < count {
                            self.upgrade_index += 1;
                        }
                    }
                    true
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    let Some(i) = self.pick_list.get().and_then(|l| l.item_at(mouse.column, mouse.row)) else {
                        return false;
                    };
                    let count = match (&self.game, self.upgrade_unit_id) {
                        (Some(g), Some(uid)) => g.upgrade_options(uid).len(),
                        _ => 0,
                    };
                    if i >= count {
                        return false;
                    }
                    if i == self.upgrade_index {
                        self.handle_upgrade_key(KeyEvent::from(KeyCode::Enter));
                    } else {
                        self.upgrade_index = i;
                    }
                    true
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.screen = Screen::Playing;
                    true
                }
                _ => false,
            },
            Screen::CampaignHQ => match mouse.kind {
                MouseEventKind::ScrollUp => {
                    if self.hq_mode == HqMode::Roster {
                        self.hq_unit_idx = self.hq_unit_idx.saturating_sub(1);
                    } else {
                        self.hq_sub_idx = self.hq_sub_idx.saturating_sub(1);
                    }
                    true
                }
                MouseEventKind::ScrollDown => {
                    if self.hq_mode == HqMode::Roster {
                        if let Some(p) = &self.progress {
                            if self.hq_unit_idx + 1 < p.core_army.len() {
                                self.hq_unit_idx += 1;
                            }
                        }
                    } else {
                        self.hq_sub_idx += 1;
                        self.clamp_hq_sub_idx();
                    }
                    true
                }
                MouseEventKind::Down(MouseButton::Right) if self.hq_mode != HqMode::Roster => {
                    self.hq_mode = HqMode::Roster;
                    true
                }
                MouseEventKind::Down(MouseButton::Left) => self.handle_hq_click(mouse.column, mouse.row),
                _ => false,
            },
            // The result sheet acts only through its keycaps (handled above).
            Screen::ScenarioEnd => false,
            // The start window acts through its keycaps and option rows (handled above).
            Screen::CampaignSetup => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    self.screen = Screen::MainMenu;
                    true
                } else {
                    false
                }
            }
        }
    }

    fn handle_playing_mouse(&mut self, mouse: MouseEvent) -> bool {
        if self.is_ai_animating() {
            if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                self.skip_ai_animation();
                return true;
            }
            return false;
        }
        let Some(g) = &self.game else { return false };
        let (vis_cols, vis_rows) = self.visible_map_grid();

        match mouse.kind {
            MouseEventKind::ScrollUp => {
                let prev = self.camera_row;
                self.camera_row = (self.camera_row - 1).max(0);
                self.camera_row != prev
            }
            MouseEventKind::ScrollDown => {
                let prev = self.camera_row;
                let max_row = (g.height as i32 - vis_rows).max(0);
                self.camera_row = (self.camera_row + 1).min(max_row);
                self.camera_row != prev
            }
            MouseEventKind::ScrollLeft => {
                let prev = self.camera_col;
                self.camera_col = (self.camera_col - 1).max(0);
                self.camera_col != prev
            }
            MouseEventKind::ScrollRight => {
                let prev = self.camera_col;
                let max_col = (g.width as i32 - vis_cols).max(0);
                self.camera_col = (self.camera_col + 1).min(max_col);
                self.camera_col != prev
            }
            MouseEventKind::Moved => {
                // Only redraw if the hovered hex actually changed! (Huge speed boost for Sixel)
                if let Some(hex) = self.screen_to_hex(mouse.column, mouse.row) {
                    if hex != self.cursor {
                        self.cursor = hex;
                        return true;
                    }
                }
                false
            }
            MouseEventKind::Down(MouseButton::Left) => {
                self.status_message = None;
                if let Some(hex) = self.minimap_to_hex(mouse.column, mouse.row) {
                    self.jump_camera_to(hex);
                    return true;
                }
                if let Some(hex) = self.screen_to_hex(mouse.column, mouse.row) {
                    self.cursor = hex;
                    self.gfx_cursor = Some(hex);
                    self.activate_cursor();
                    if let Some(g) = &self.game {
                        if g.outcome != ScenarioOutcome::Ongoing {
                            self.screen = Screen::ScenarioEnd;
                        }
                    }
                    return true;
                }
                false
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(hex) = self.minimap_to_hex(mouse.column, mouse.row) {
                    if hex != self.cursor {
                        self.jump_camera_to(hex);
                        return true;
                    }
                }
                false
            }
            MouseEventKind::Down(MouseButton::Right) => {
                self.status_message = None;
                let had = self.selected_unit_id.is_some() || self.gfx_cursor.is_some();
                self.clear_selection();
                self.gfx_cursor = None;
                had
            }
            _ => false,
        }
    }

    fn visible_map_grid(&self) -> (i32, i32) {
        let mr = self.map_rect;
        if self.pixel_mode {
            let zoom = self.gfx_zoom();
            let (fw, fh) = (
                self.gfx_font_size.0.max(6) as i32,
                self.gfx_font_size.1.max(12) as i32,
            );
            let dx = (BASE_HEX_DX * zoom).round() as i32;
            let dy = (BASE_HEX_DY * zoom).round() as i32;
            let cols = (((mr.width as i32) * fw - MARGIN_X) / dx.max(1)).max(1);
            let rows = (((mr.height as i32) * fh - MARGIN_Y) / dy.max(1)).max(1);
            (cols, rows)
        } else {
            let cols = ((mr.width as i32).saturating_sub(2) / 8).max(1);
            let rows = ((mr.height as i32).saturating_sub(3) / 4).max(1);
            (cols, rows)
        }
    }

    /// Converts terminal (col, row) inside `self.map_rect` to exact odd-q Hex coordinates.
    pub fn screen_to_hex(&self, mx: u16, my: u16) -> Option<Hex> {
        let g = self.game.as_ref()?;
        if self.pixel_mode {
            return pixel_screen_to_hex(
                mx,
                my,
                self.map_rect,
                self.gfx_font_size,
                self.camera_col,
                self.camera_row,
                self.gfx_zoom(),
                g,
            );
        }
        let mr = self.map_rect;
        if mx < mr.x || mx >= mr.x + mr.width || my < mr.y || my >= mr.y + mr.height {
            return None;
        }
        let rx = (mx - mr.x) as f64;
        let ry = (my - mr.y) as f64;

        let approx_c = (rx / 8.0).floor() as i32 + self.camera_col;
        let approx_r = (ry / 4.0).floor() as i32 + self.camera_row;

        let mut best: Option<(Hex, f64)> = None;
        for c in (approx_c - 1)..=(approx_c + 1) {
            for r in (approx_r - 1)..=(approx_r + 1) {
                let h = Hex::new(c, r);
                if !g.in_bounds(h) {
                    continue;
                }
                let cx = ((c - self.camera_col) * 8) as f64 + 4.5;
                let cy = ((r - self.camera_row) * 4 + (c & 1) * 2) as f64 + 2.0;
                let dx = (rx - cx) / 4.6;
                let dy = (ry - cy) / 2.2;
                let dist2 = dx * dx + dy * dy;
                if dist2 <= 1.25 && best.map(|b| dist2 < b.1).unwrap_or(true) {
                    best = Some((h, dist2));
                }
            }
        }
        best.map(|(h, _)| h)
    }

    /// Converts terminal (col, row) inside `self.minimap_rect` to map Hex coordinates.
    pub fn minimap_to_hex(&self, mx: u16, my: u16) -> Option<Hex> {
        let mr = self.minimap_rect;
        if mr.width == 0
            || mr.height == 0
            || mx < mr.x
            || mx >= mr.x + mr.width
            || my < mr.y
            || my >= mr.y + mr.height
        {
            return None;
        }
        let g = self.game.as_ref()?;
        if g.width == 0 || g.height == 0 {
            return None;
        }
        let disp_w = (g.width as u16).min(mr.width);
        let disp_h_cells = ((g.height.div_ceil(2)) as u16).min(mr.height);
        let off_x = (mr.width.saturating_sub(disp_w)) / 2;
        let off_y = (mr.height.saturating_sub(disp_h_cells)) / 2;

        if mx < mr.x + off_x
            || mx >= mr.x + off_x + disp_w
            || my < mr.y + off_y
            || my >= mr.y + off_y + disp_h_cells
        {
            return None;
        }

        let rel_x = (mx - (mr.x + off_x)) as usize;
        let rel_y = (my - (mr.y + off_y)) as usize;
        let col = ((rel_x * g.width) / disp_w as usize).min(g.width - 1) as i32;
        let row = (((rel_y * 2) * g.height) / (disp_h_cells as usize * 2)).min(g.height - 1) as i32;
        Some(Hex::new(col, row))
    }

    fn jump_camera_to(&mut self, hex: Hex) {
        self.cursor = hex;
        self.gfx_cursor = Some(hex);
        let (vis_cols, vis_rows) = self.visible_map_grid();
        if let Some(g) = &self.game {
            let max_col = (g.width as i32 - vis_cols).max(0);
            let max_row = (g.height as i32 - vis_rows).max(0);
            self.camera_col = (hex.col - vis_cols / 2).clamp(0, max_col);
            self.camera_row = (hex.row - vis_rows / 2).clamp(0, max_row);
        }
    }

    fn handle_menu_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.selected_campaign = self.selected_campaign.saturating_sub(1);
                self.selected_scenario = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.selected_campaign + 1 < self.campaigns.len() {
                    self.selected_campaign += 1;
                    self.selected_scenario = 0;
                }
            }
            KeyCode::Left | KeyCode::Char('h') if self.dev_mode => {
                self.selected_scenario = self.selected_scenario.saturating_sub(1);
            }
            KeyCode::Right | KeyCode::Char('l') if self.dev_mode => {
                if let Some(camp) = self.campaigns.get(self.selected_campaign) {
                    if self.selected_scenario + 1 < camp.scenarios.len() {
                        self.selected_scenario += 1;
                    }
                }
            }
            KeyCode::Char(c @ '1'..='9') if self.dev_mode => {
                let idx = (c as u8 - b'1') as usize;
                if let Some(camp) = self.campaigns.get(self.selected_campaign) {
                    if idx < camp.scenarios.len() {
                        self.selected_scenario = idx;
                    }
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if !self.campaigns.is_empty() {
                    self.open_campaign_setup(self.selected_campaign);
                }
            }
            KeyCode::Char('?') => self.open_help(),
            KeyCode::Char('w') | KeyCode::Char('L') | KeyCode::F(9) => {
                // A damaged file has no summary but still exists: loading it reports why it fails.
                if self.save_summary.is_some() || self.save_path.exists() {
                    self.load_saved_game();
                } else {
                    self.status_message = Some("Brak zapisanej gry do wczytania.".to_string());
                }
            }
            _ => {}
        }
    }

    /// Campaign start window: ↑↓ choose in the focused list, ←→ / Tab switch lists, 1–3 pick a
    /// difficulty and p / t / l an opponent directly (the rows are clickable the same way),
    /// Enter starts the campaign, Esc returns to the Main Menu.
    fn handle_setup_key(&mut self, key: KeyEvent) {
        use crate::game::Difficulty;
        let step = |list_len: usize, cur: usize, down: bool| if down { (cur + 1).min(list_len - 1) } else { cur.saturating_sub(1) };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.screen = Screen::MainMenu,
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.start_campaign_with(self.setup_campaign, self.setup_difficulty, self.setup_ai);
            }
            KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right | KeyCode::Char('h') => {
                self.setup_focus = 1 - self.setup_focus;
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Char('k') | KeyCode::Char('j') => {
                let down = matches!(key.code, KeyCode::Down | KeyCode::Char('j'));
                if self.setup_focus == 0 {
                    let i = Difficulty::ALL.iter().position(|d| *d == self.setup_difficulty).unwrap_or(1);
                    self.setup_difficulty = Difficulty::ALL[step(Difficulty::ALL.len(), i, down)];
                } else {
                    let i = AiKind::ALL.iter().position(|k| *k == self.setup_ai).unwrap_or(1);
                    self.setup_ai = AiKind::ALL[step(AiKind::ALL.len(), i, down)];
                }
            }
            KeyCode::Char(c @ '1'..='3') => {
                self.setup_difficulty = Difficulty::ALL[(c as u8 - b'1') as usize];
                self.setup_focus = 0;
            }
            KeyCode::Char('p') => {
                self.setup_ai = AiKind::Basic;
                self.setup_focus = 1;
            }
            KeyCode::Char('t') => {
                self.setup_ai = AiKind::Tactical;
                self.setup_focus = 1;
            }
            KeyCode::Char('l') => {
                self.setup_ai = AiKind::Llm;
                self.setup_focus = 1;
            }
            KeyCode::Char('?') => self.open_help(),
            _ => {}
        }
    }

    fn handle_briefing_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                if self.progress.as_ref().map(|p| p.scenario_idx > 0).unwrap_or(false) {
                    self.screen = Screen::CampaignHQ;
                } else {
                    self.screen = Screen::MainMenu;
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.launch_current_battle();
            }
            KeyCode::Char('?') => self.open_help(),
            _ => {}
        }
    }

    fn handle_playing_key(&mut self, key: KeyEvent) {
        if self.is_ai_animating() {
            if matches!(key.code, KeyCode::Char(' ') | KeyCode::Enter | KeyCode::Esc) {
                self.skip_ai_animation();
            }
            return;
        }
        match key.code {
            KeyCode::Char('q') => {
                self.confirm_dialog = Some(ConfirmAction::LeaveScenario);
                return;
            }
            KeyCode::Char('?') => {
                self.open_help();
                return;
            }
            KeyCode::Esc => {
                self.clear_selection();
                return;
            }
            KeyCode::Left | KeyCode::Char('h') => self.move_cursor(-1, 0),
            KeyCode::Right | KeyCode::Char('l') => self.move_cursor(1, 0),
            KeyCode::Up | KeyCode::Char('k') => self.move_cursor(0, -1),
            KeyCode::Down | KeyCode::Char('j') => self.move_cursor(0, 1),
            KeyCode::Enter | KeyCode::Char(' ') => self.activate_cursor(),
            KeyCode::Char('n') | KeyCode::Tab => self.cycle_next_ready_unit(),
            KeyCode::Char('r') => self.try_reinforce(false),
            KeyCode::Char('e') => self.try_reinforce(true),
            KeyCode::Char('s') => self.try_resupply(),
            KeyCode::Char('m') => self.try_toggle_embark(),
            KeyCode::Char('u') => self.open_upgrade_modal(),
            KeyCode::Char('p') => self.open_purchase_modal(),
            KeyCode::Char('z') | KeyCode::Backspace => self.try_undo_move(),
            KeyCode::F(5) | KeyCode::Char('S') => self.save_current_game(),
            KeyCode::F(9) | KeyCode::Char('L') => self.request_load(),
            KeyCode::Char('a') => {
                self.air_layer = !self.air_layer;
                self.status_message = Some(if self.air_layer {
                    "Warstwa mapy: ✈  POWIETRZE (naciśnij [a], aby wrócić na Ziemię)".to_string()
                } else {
                    "Warstwa mapy: 🗺  ZIEMIA (naciśnij [a], aby przełączyć na Powietrze)".to_string()
                });
            }
            KeyCode::Char('v') => {
                let next = self.tileset.next();
                self.set_tileset(next);
                if self.status_message.is_none() {
                    self.status_message = Some(if self.pixel_mode {
                        format!("Zestaw żetonów i terenu: {}", next.label())
                    } else {
                        format!("Zestaw żetonów i terenu: {} (widoczny w trybie graficznym, klawisz g)", next.label())
                    });
                }
            }
            KeyCode::Char('g') => {
                self.pixel_mode = !self.pixel_mode;
                let label = if self.pixel_mode {
                    format!(
                        "Tryb grafiki pikselowej ({} {}%)",
                        self.gfx_protocol_label,
                        (self.gfx_zoom() * 100.0).round() as i32
                    )
                } else {
                    "Tryb tekstowy UTF-8".to_string()
                };
                self.status_message = Some(label);
            }
            KeyCode::Char('+') | KeyCode::Char('=') if self.pixel_mode => {
                if self.gfx_zoom_idx + 1 < ZOOM_LEVELS.len() {
                    self.gfx_zoom_idx += 1;
                    self.status_message = Some(format!(
                        "Powiększenie mapy: {}%",
                        (self.gfx_zoom() * 100.0).round() as i32
                    ));
                }
            }
            KeyCode::Char('-') | KeyCode::Char('_') if self.pixel_mode => {
                if self.gfx_zoom_idx > 0 {
                    self.gfx_zoom_idx -= 1;
                    self.status_message = Some(format!(
                        "Powiększenie mapy: {}%",
                        (self.gfx_zoom() * 100.0).round() as i32
                    ));
                }
            }
            KeyCode::Char('0') if self.pixel_mode => {
                self.gfx_zoom_idx = DEFAULT_ZOOM_IDX;
                self.status_message = Some(format!(
                    "Domyślne powiększenie: {}%",
                    (self.gfx_zoom() * 100.0).round() as i32
                ));
            }
            KeyCode::Char('f') => {
                if let Some(g) = self.game.as_mut() {
                    g.fow_enabled = !g.fow_enabled;
                    let state = if g.fow_enabled { "WŁĄCZONA" } else { "WYŁĄCZONA" };
                    self.status_message = Some(format!("Mgła wojny: {}", state));
                }
                self.refresh_selection_overlays();
            }
            KeyCode::Char('t') => {
                if self
                    .game
                    .as_ref()
                    .map(|g| g.deployment_phase)
                    .unwrap_or(false)
                {
                    if let Some(g) = self.game.as_mut() {
                        g.finish_deployment();
                    }
                    self.clear_selection();
                    self.status_message = Some("Rozpoczęto bitwę! Powodzenia, Dowódco!".to_string());
                } else {
                    self.end_turn();
                }
            }
            _ => {}
        }

        if let Some(g) = &self.game {
            if g.outcome != ScenarioOutcome::Ongoing {
                self.screen = Screen::ScenarioEnd;
            }
        }
    }

    fn handle_purchase_key(&mut self, key: KeyEvent) {
        let Some(g) = self.game.as_ref() else {
            self.screen = Screen::Playing;
            return;
        };
        let count = g.purchasable_units(Side::Player).len();

        match key.code {
            KeyCode::Esc | KeyCode::Char('p') | KeyCode::Char('q') => {
                self.screen = Screen::Playing;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.purchase_index = self.purchase_index.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.purchase_index + 1 < count {
                    self.purchase_index += 1;
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if let Some(deploy_hex) = self.purchase_deploy_hex {
                    let type_id = g
                        .purchasable_units(Side::Player)
                        .get(self.purchase_index)
                        .map(|u| u.id.clone());
                    if let Some(tid) = type_id {
                        if let Some(game) = self.game.as_mut() {
                            match game.purchase_unit(Side::Player, &tid, deploy_hex) {
                                Ok(()) => {
                                    self.cursor = deploy_hex;
                                    self.screen = Screen::Playing;
                                }
                                Err(e) => {
                                    self.status_message = Some(e);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_upgrade_key(&mut self, key: KeyEvent) {
        let (Some(g), Some(uid)) = (self.game.as_ref(), self.upgrade_unit_id) else {
            self.screen = Screen::Playing;
            return;
        };
        let opts = g.upgrade_options(uid);

        match key.code {
            KeyCode::Esc | KeyCode::Char('u') | KeyCode::Char('q') => {
                self.screen = Screen::Playing;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.upgrade_index = self.upgrade_index.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.upgrade_index + 1 < opts.len() {
                    self.upgrade_index += 1;
                }
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if let Some((target_id, _)) = opts.get(self.upgrade_index).cloned() {
                    if let Some(game) = self.game.as_mut() {
                        match game.upgrade_unit(uid, &target_id) {
                            Ok(()) => {
                                self.clear_selection();
                                self.screen = Screen::Playing;
                            }
                            Err(e) => {
                                self.status_message = Some(e);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_end_key(&mut self, key: KeyEvent) {
        match key.code {
            // Esc never leaves a battle's result: leaving early would skip the campaign's progress.
            KeyCode::Char('q') => {
                self.confirm_dialog = Some(ConfirmAction::LeaveScenario);
            }
            KeyCode::Char('r') => {
                self.launch_current_battle();
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.advance_after_battle();
            }
            _ => {}
        }
    }

    fn advance_after_battle(&mut self) {
        let Some(g) = &self.game else {
            self.screen = Screen::MainMenu;
            return;
        };
        let won = matches!(
            g.outcome,
            ScenarioOutcome::MajorVictory | ScenarioOutcome::MinorVictory
        );
        let victory_bonus = match g.outcome {
            ScenarioOutcome::MajorVictory => 150,
            ScenarioOutcome::MinorVictory => 80,
            _ => 0,
        };
        let next_idx_opt = g.next_scenario_index();
        let survivors = g.extract_core_army();
        let remaining_prestige = g.player_prestige + victory_bonus;

        if let (true, Some(next_idx)) = (won, next_idx_opt) {
            if let Some(prog) = self.progress.as_mut() {
                prog.scenario_idx = next_idx;
                prog.prestige = remaining_prestige;
                prog.core_army = survivors;
            }
            self.hq_mode = HqMode::Roster;
            self.hq_unit_idx = 0;
            self.hq_sub_idx = 0;
            self.screen = Screen::CampaignHQ;
            self.save_current_game();
        } else {
            self.go_to_main_menu();
        }
    }

    fn move_cursor(&mut self, dc: i32, dr: i32) {
        let Some(g) = &self.game else { return };
        let nc = (self.cursor.col + dc).clamp(0, g.width.saturating_sub(1) as i32);
        let nr = (self.cursor.row + dr).clamp(0, g.height.saturating_sub(1) as i32);
        self.cursor = Hex::new(nc, nr);
    }

    pub fn ensure_camera_visible(&mut self, vis_cols: i32, vis_rows: i32) {
        let Some(g) = &self.game else { return };
        let vc = vis_cols.max(3);
        let vr = vis_rows.max(3);

        if self.cursor.col < self.camera_col + 1 {
            self.camera_col = (self.cursor.col - 1).max(0);
        } else if self.cursor.col >= self.camera_col + vc - 1 {
            self.camera_col = self.cursor.col - vc + 2;
        }
        if self.cursor.row < self.camera_row + 1 {
            self.camera_row = (self.cursor.row - 1).max(0);
        } else if self.cursor.row >= self.camera_row + vr - 1 {
            self.camera_row = self.cursor.row - vr + 2;
        }

        let max_col = (g.width as i32 - vc).max(0);
        let max_row = (g.height as i32 - vr).max(0);
        self.camera_col = self.camera_col.clamp(0, max_col);
        self.camera_row = self.camera_row.clamp(0, max_row);
    }

    pub(super) fn clear_selection(&mut self) {
        self.selected_unit_id = None;
        self.reachable.clear();
        self.transport_reachable.clear();
        self.attackable_hexes.clear();
        // Declining / deselecting cancels any optional Advance After Combat offer
        if let Some(g) = self.game.as_mut() {
            g.pending_advance = None;
        }
    }

    fn try_toggle_embark(&mut self) {
        let uid = self.selected_unit_id.or_else(|| {
            self.game
                .as_ref()
                .and_then(|g| g.unit_at_layer(self.cursor, self.air_layer))
                .filter(|u| u.side == Side::Player)
                .map(|u| u.id)
        });
        let Some(uid) = uid else {
            self.status_message = Some("Wybierz jednostkę z transportem, aby wsiąść/wysiąść [m].".to_string());
            return;
        };
        if let Some(g) = self.game.as_mut() {
            match g.toggle_embark(uid) {
                Ok(now_embarked) => {
                    self.selected_unit_id = Some(uid);
                    self.status_message = Some(if now_embarked {
                        "Jednostka załadowana do transportu (naciśnij [m], aby wyładować).".to_string()
                    } else {
                        "Jednostka wyładowana z transportu — gotowa do walki.".to_string()
                    });
                }
                Err(e) => self.status_message = Some(e),
            }
        }
        self.refresh_selection_overlays();
    }

    fn refresh_selection_overlays(&mut self) {
        self.reachable.clear();
        self.transport_reachable.clear();
        self.attackable_hexes.clear();
        let Some(uid) = self.selected_unit_id else { return };
        let Some(g) = &self.game else { return };
        if g.unit_by_id(uid).is_none() {
            self.selected_unit_id = None;
            return;
        }
        if g.deployment_phase {
            return;
        }
        let (normal, tr_only) = g.reachable_split_for_unit(uid);
        self.reachable = normal;
        self.transport_reachable = tr_only;
        for tid in g.attackable_targets(uid) {
            if let Some(t) = g.unit_by_id(tid) {
                self.attackable_hexes.insert(t.pos);
            }
        }
    }

    fn activate_cursor(&mut self) {
        let Some(g) = self.game.as_mut() else { return };
        let cursor = self.cursor;

        // Pre-battle Deployment Phase: click a player unit, then click any deployment hex to move/swap it
        if g.deployment_phase {
            if let Some(sel_id) = self.selected_unit_id {
                if g.unit_by_id(sel_id).map(|u| u.pos) == Some(cursor) {
                    self.clear_selection();
                    return;
                }
                if g.deployment_hexes.contains(&cursor) {
                    match g.redeploy_unit(sel_id, cursor) {
                        Ok(()) => self.clear_selection(),
                        Err(e) => self.status_message = Some(e),
                    }
                    return;
                }
            }
            if let Some(unit) = g.unit_at_layer(cursor, self.air_layer) {
                if unit.side == Side::Player {
                    self.selected_unit_id = Some(unit.id);
                    return;
                }
            }
            self.clear_selection();
            return;
        }

        if let Some(sel_id) = self.selected_unit_id {
            // Check attack first (allows bombers to attack ground units directly underneath them on `cursor`!)
            if self.attackable_hexes.contains(&cursor) {
                let targets_here: Vec<u32> = g
                    .attackable_targets(sel_id)
                    .into_iter()
                    .filter(|&tid| g.unit_by_id(tid).map(|u| u.pos) == Some(cursor))
                    .collect();
                let preferred = targets_here
                    .iter()
                    .copied()
                    .find(|&tid| {
                        g.unit_by_id(tid)
                            .map(|u| g.unit_is_air(u) == self.air_layer)
                            .unwrap_or(false)
                    })
                    .or_else(|| targets_here.first().copied());
                if let Some(target_id) = preferred {
                    match g.resolve_combat(sel_id, target_id, false) {
                        Ok(_) => {
                            let has_pending_adv = g.pending_advance.map(|(id, _)| id) == Some(sel_id);
                            let can_still_move = g
                                .unit_by_id(sel_id)
                                .map(|u| u.strength > 0 && (!u.has_moved || has_pending_adv))
                                .unwrap_or(false);
                            if has_pending_adv {
                                let overrun = g.pending_overrun.map(|(id, _)| id) == Some(sel_id);
                                let kept_move = g.unit_by_id(sel_id).map(|u| !u.has_moved).unwrap_or(false);
                                let cost = if kept_move { " Zajęcie pola zużywa zachowany ruch." } else { "" };
                                self.status_message = Some(if overrun {
                                    format!("Przełamanie: kliknij zwolniony heks, by go zająć i zaatakować ponownie.{} Esc: zostań.", cost)
                                } else {
                                    format!("Możesz zająć zwolniony heks (bez kolejnego ataku).{} Esc: zostań.", cost)
                                });
                            }
                            if can_still_move {
                                self.refresh_selection_overlays();
                            } else {
                                self.clear_selection();
                            }
                        }
                        Err(e) => self.status_message = Some(e),
                    }
                    return;
                }
            }

            if g.unit_by_id(sel_id).map(|u| u.pos) == Some(cursor) {
                self.clear_selection();
                return;
            }

            if self.reachable.contains_key(&cursor) || self.transport_reachable.contains_key(&cursor) {
                match g.move_unit(sel_id, cursor) {
                    Ok(()) => {
                        let (has_more_move, is_embarked) = g
                            .unit_by_id(sel_id)
                            .map(|u| (!u.has_moved, u.embarked))
                            .unwrap_or((false, false));
                        let can_attack = !g.attackable_targets(sel_id).is_empty();
                        if has_more_move || can_attack || is_embarked {
                            self.refresh_selection_overlays();
                        } else {
                            self.clear_selection();
                        }
                    }
                    Err(e) => self.status_message = Some(e),
                }
                return;
            }
        }

        if let Some(unit) = g.unit_at_layer(cursor, self.air_layer) {
            if unit.side == Side::Player {
                let uid = unit.id;
                if g.pending_advance.map(|(id, _)| id) != Some(uid) {
                    g.pending_advance = None;
                }
                self.selected_unit_id = Some(uid);
                self.refresh_selection_overlays();
                return;
            }
        }

        self.clear_selection();
    }

    fn cycle_next_ready_unit(&mut self) {
        let Some(g) = &self.game else { return };
        let ready: Vec<(u32, Hex)> = g
            .units
            .iter()
            .filter(|u| u.side == Side::Player && g.unit_can_act(u))
            .map(|u| (u.id, u.pos))
            .collect();
        if ready.is_empty() {
            self.clear_selection();
            self.status_message = Some(
                "Wszystkie jednostki wykonały już akcje. Naciśnij [t], aby zakończyć turę."
                    .to_string(),
            );
            return;
        }
        let next_idx = if let Some(cur) = self.selected_unit_id {
            ready
                .iter()
                .position(|(id, _)| *id == cur)
                .map(|i| (i + 1) % ready.len())
                .unwrap_or(0)
        } else {
            0
        };
        let (uid, pos) = ready[next_idx];
        if let Some(g) = self.game.as_mut() {
            if g.pending_advance.map(|(id, _)| id) != Some(uid) {
                g.pending_advance = None;
            }
        }
        self.cursor = pos;
        self.selected_unit_id = Some(uid);
        self.refresh_selection_overlays();
    }

    fn try_reinforce(&mut self, elite: bool) {
        let Some(uid) = self.selected_unit_id.or_else(|| {
            self.game
                .as_ref()
                .and_then(|g| g.unit_at_layer(self.cursor, self.air_layer))
                .filter(|u| u.side == Side::Player)
                .map(|u| u.id)
        }) else {
            self.status_message = Some("Wybierz własną jednostkę, aby ją uzupełnić.".to_string());
            return;
        };
        if let Some(g) = self.game.as_mut() {
            match g.reinforce_unit(uid, elite) {
                Ok(()) => self.clear_selection(),
                Err(e) => self.status_message = Some(e),
            }
        }
    }

    fn try_resupply(&mut self) {
        let Some(uid) = self.selected_unit_id.or_else(|| {
            self.game
                .as_ref()
                .and_then(|g| g.unit_at_layer(self.cursor, self.air_layer))
                .filter(|u| u.side == Side::Player)
                .map(|u| u.id)
        }) else {
            self.status_message =
                Some("Wybierz własną jednostkę, aby uzupełnić amunicję.".to_string());
            return;
        };
        if let Some(g) = self.game.as_mut() {
            match g.resupply_unit(uid) {
                Ok(()) => self.clear_selection(),
                Err(e) => self.status_message = Some(e),
            }
        }
    }

    fn try_undo_move(&mut self) {
        let result = self.game.as_mut().map(|g| g.undo_last_move());
        match result {
            Some(Ok((uid, pos))) => {
                self.cursor = pos;
                self.selected_unit_id = Some(uid);
                self.refresh_selection_overlays();
            }
            Some(Err(e)) => {
                self.status_message = Some(e);
            }
            None => {}
        }
    }

    fn open_upgrade_modal(&mut self) {
        let Some(uid) = self.selected_unit_id.or_else(|| {
            self.game
                .as_ref()
                .and_then(|g| g.unit_at_layer(self.cursor, self.air_layer))
                .filter(|u| u.side == Side::Player)
                .map(|u| u.id)
        }) else {
            self.status_message = Some("Wybierz własną jednostkę, aby ją ulepszyć.".to_string());
            return;
        };
        let Some(g) = &self.game else { return };
        let opts = g.upgrade_options(uid);
        if opts.is_empty() {
            self.status_message = Some("Ta jednostka nie ma dostępnych ulepszeń.".to_string());
            return;
        }
        self.upgrade_unit_id = Some(uid);
        self.upgrade_index = 0;
        self.screen = Screen::UpgradeModal;
    }

    pub(super) fn open_purchase_modal(&mut self) {
        let Some(g) = &self.game else { return };
        let open_hexes = g.available_deploy_hexes(Side::Player);
        if open_hexes.is_empty() {
            self.status_message = Some(
                "Brak wolnego punktu mobilizacji (zwolnij swoje miasto/obóz z symbolem '+')."
                    .to_string(),
            );
            return;
        }
        let chosen = if open_hexes.contains(&self.cursor) {
            self.cursor
        } else {
            open_hexes[0]
        };
        self.purchase_deploy_hex = Some(chosen);
        self.purchase_index = 0;
        self.screen = Screen::PurchaseModal;
    }

    fn end_turn(&mut self) {
        self.clear_selection();
        if let Some(g) = self.game.as_mut() {
            g.end_player_turn();
            let runner = AiTurnRunner::new(g, Side::Enemy, self.ai_kind, &self.llm_cfg);
            self.ai_runner = Some(runner);
            self.ai_banner = Some("Przeciwnik planuje manewry...".to_string());
            self.ai_next_step_at = Some(Instant::now() + Duration::from_millis(480));
        }
    }
}
