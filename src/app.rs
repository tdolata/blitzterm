use crate::ai::{AiStepResult, AiTurnRunner};
use crate::data::LoadedCampaign;
use crate::game::{overstrength_step_cost, upgrade_cost, CoreUnit, GameState, ScenarioOutcome, Side};
use crate::gfx::{
    pixel_screen_to_hex, BASE_HEX_DX, BASE_HEX_DY, DEFAULT_ZOOM_IDX, MARGIN_X, MARGIN_Y,
    ZOOM_LEVELS,
};
use crate::hex::Hex;
use crate::save::{default_save_path, read_save, read_save_summary, write_save, SaveGame, SavedScreen};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub const MAX_CORE_UNITS: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    QuitApp,
    LeaveScenario,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    MainMenu,
    CampaignHQ,
    Briefing,
    Playing,
    PurchaseModal,
    UpgradeModal,
    HelpModal,
    ScenarioEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HqMode {
    Roster,
    Upgrade,
    Purchase,
    Transport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CampaignProgress {
    pub campaign_idx: usize,
    pub scenario_idx: usize,
    pub prestige: i32,
    pub core_army: Vec<CoreUnit>,
    pub next_recruit_num: usize,
}

pub struct App {
    pub campaigns: Vec<LoadedCampaign>,
    pub dev_mode: bool,
    pub pixel_mode: bool,
    pub gfx_zoom_idx: usize,
    pub gfx_font_size: (u16, u16),
    pub gfx_protocol_label: &'static str,
    pub selected_campaign: usize,
    pub selected_scenario: usize,
    pub progress: Option<CampaignProgress>,
    pub hq_mode: HqMode,
    pub hq_unit_idx: usize,
    pub hq_sub_idx: usize,
    pub screen: Screen,
    pub game: Option<GameState>,
    pub cursor: Hex,
    /// Cursor hex rendered on the pixel-art map (updated on clicks/keyboard, NOT on mouse hover,
    /// so hovering over hexes updates the text Inspector instantaneously without re-encoding Sixel).
    pub gfx_cursor: Option<Hex>,
    pub camera_col: i32,
    pub camera_row: i32,
    pub selected_unit_id: Option<u32>,
    pub air_layer: bool,
    pub reachable: HashMap<Hex, i32>,
    pub transport_reachable: HashMap<Hex, i32>,
    pub attackable_hexes: HashSet<Hex>,
    pub purchase_index: usize,
    pub purchase_deploy_hex: Option<Hex>,
    pub upgrade_unit_id: Option<u32>,
    pub upgrade_index: usize,
    pub help_page: usize,
    pub confirm_dialog: Option<ConfirmAction>,
    pub status_message: Option<String>,
    pub save_summary: Option<String>,
    pub should_quit: bool,
    /// Last rendered map inner rect for accurate mouse-to-hex picking.
    pub map_rect: Rect,
    /// Last rendered minimap inner rect for click-to-jump camera navigation.
    pub minimap_rect: Rect,
    /// Last rendered Load Game button rect on the Main Menu.
    pub menu_load_rect: Rect,
    /// Non-blocking animated Enemy AI turn state.
    pub ai_runner: Option<AiTurnRunner>,
    ai_next_step_at: Option<Instant>,
    pub ai_highlight_actor: Option<Hex>,
    pub ai_highlight_target: Option<Hex>,
    pub ai_highlight_is_attack: bool,
    pub ai_banner: Option<String>,
}

impl App {
    pub fn new(
        campaigns: Vec<LoadedCampaign>,
        dev_mode: bool,
        pixel_mode: bool,
        gfx_font_size: (u16, u16),
        gfx_protocol_label: &'static str,
    ) -> Self {
        let save_summary = read_save_summary(&default_save_path());
        Self {
            campaigns,
            dev_mode,
            pixel_mode,
            gfx_zoom_idx: DEFAULT_ZOOM_IDX,
            gfx_font_size,
            gfx_protocol_label,
            selected_campaign: 0,
            selected_scenario: 0,
            progress: None,
            hq_mode: HqMode::Roster,
            hq_unit_idx: 0,
            hq_sub_idx: 0,
            screen: Screen::MainMenu,
            game: None,
            cursor: Hex::new(0, 0),
            gfx_cursor: None,
            camera_col: 0,
            camera_row: 0,
            selected_unit_id: None,
            air_layer: false,
            reachable: HashMap::new(),
            transport_reachable: HashMap::new(),
            attackable_hexes: HashSet::new(),
            purchase_index: 0,
            purchase_deploy_hex: None,
            upgrade_unit_id: None,
            upgrade_index: 0,
            help_page: 0,
            confirm_dialog: None,
            status_message: None,
            save_summary,
            should_quit: false,
            map_rect: Rect::default(),
            minimap_rect: Rect::default(),
            menu_load_rect: Rect::default(),
            ai_runner: None,
            ai_next_step_at: None,
            ai_highlight_actor: None,
            ai_highlight_target: None,
            ai_highlight_is_attack: false,
            ai_banner: None,
        }
    }

    pub fn gfx_zoom(&self) -> f32 {
        ZOOM_LEVELS[self.gfx_zoom_idx.min(ZOOM_LEVELS.len() - 1)]
    }

    pub fn is_ai_animating(&self) -> bool {
        self.ai_runner.is_some()
    }

    fn clear_ai_animation(&mut self) {
        self.ai_runner = None;
        self.ai_next_step_at = None;
        self.ai_highlight_actor = None;
        self.ai_highlight_target = None;
        self.ai_highlight_is_attack = false;
        self.ai_banner = None;
    }

    /// Advances animated AI turn when its timer fires. Returns true if state changed and needs redraw.
    pub fn tick(&mut self) -> bool {
        if self.ai_runner.is_none() {
            return false;
        }
        if let Some(next_at) = self.ai_next_step_at {
            if Instant::now() < next_at {
                return false;
            }
        }

        let Some(mut runner) = self.ai_runner.take() else {
            return false;
        };

        if let Some(g) = self.game.as_mut() {
            // Skip invisible Fog-of-War actions immediately; animate every visible enemy action
            loop {
                match runner.step(g) {
                    AiStepResult::Action {
                        actor_hex,
                        target_hex,
                        is_attack,
                        visible,
                        banner,
                    } => {
                        if visible {
                            self.ai_highlight_actor = Some(actor_hex);
                            self.ai_highlight_target = target_hex;
                            self.ai_highlight_is_attack = is_attack;
                            self.ai_banner = Some(banner);
                            self.cursor = actor_hex;
                            let delay_ms = if is_attack { 2320 } else { 1440 };
                            self.ai_next_step_at =
                                Some(Instant::now() + Duration::from_millis(delay_ms));
                            self.ai_runner = Some(runner);
                            return true;
                        }
                    }
                    AiStepResult::Done => {
                        g.end_enemy_turn();
                        break;
                    }
                }
            }
        }

        self.clear_ai_animation();
        if let Some(g) = &self.game {
            if g.outcome != ScenarioOutcome::Ongoing {
                self.screen = Screen::ScenarioEnd;
            }
        }
        true
    }

    fn skip_ai_animation(&mut self) {
        if let (Some(mut runner), Some(g)) = (self.ai_runner.take(), self.game.as_mut()) {
            while !matches!(runner.step(g), AiStepResult::Done) {}
            g.end_enemy_turn();
        }
        self.clear_ai_animation();
        if let Some(g) = &self.game {
            if g.outcome != ScenarioOutcome::Ongoing {
                self.screen = Screen::ScenarioEnd;
            }
        }
    }

    pub fn refresh_save_summary(&mut self) {
        self.save_summary = read_save_summary(&default_save_path());
    }

    pub fn go_to_main_menu(&mut self) {
        self.refresh_save_summary();
        self.screen = Screen::MainMenu;
    }

    pub fn save_current_game(&mut self) {
        let Some(prog) = self.progress.clone() else {
            self.status_message = Some("Brak aktywnej kampanii do zapisania.".to_string());
            return;
        };
        let Some(camp) = self.campaigns.get(prog.campaign_idx) else {
            self.status_message = Some("Nie znaleziono danych kampanii.".to_string());
            return;
        };
        let sc_name = camp
            .scenarios
            .get(prog.scenario_idx)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "Kampania".to_string());

        let (screen, battle) = if self.screen == Screen::Playing {
            (
                SavedScreen::InBattle,
                self.game.as_ref().map(|g| g.to_saved_state()),
            )
        } else {
            (SavedScreen::CampaignHQ, None)
        };

        let save = SaveGame {
            version: 1,
            campaign_id: camp.meta.id.clone(),
            campaign_name: camp.meta.name.clone(),
            scenario_name: sc_name,
            screen,
            progress: prog,
            battle,
            cursor: Some(self.cursor),
            camera_col: self.camera_col,
            camera_row: self.camera_row,
        };

        let path = default_save_path();
        match write_save(&path, &save) {
            Ok(()) => {
                self.save_summary = read_save_summary(&path);
                self.status_message = Some(format!("Zapisano grę ({}).", path.display()));
            }
            Err(e) => {
                self.status_message = Some(format!("Błąd zapisu: {}", e));
            }
        }
    }

    pub fn load_saved_game(&mut self) {
        let path = default_save_path();
        let save = match read_save(&path) {
            Ok(s) => s,
            Err(e) => {
                self.status_message = Some(format!("Nie można wczytać zapisu: {}", e));
                return;
            }
        };

        let camp_idx = self
            .campaigns
            .iter()
            .position(|c| c.meta.id == save.campaign_id)
            .unwrap_or(save.progress.campaign_idx);
        let Some(camp) = self.campaigns.get(camp_idx).cloned() else {
            self.status_message = Some("Kampania z pliku zapisu nie istnieje.".to_string());
            return;
        };

        let mut prog = save.progress;
        prog.campaign_idx = camp_idx;
        self.selected_campaign = camp_idx;
        self.progress = Some(prog);
        self.clear_selection();

        match (save.screen, save.battle) {
            (SavedScreen::InBattle, Some(battle)) if battle.scenario_index < camp.scenarios.len() => {
                let state = GameState::from_saved_state(camp, battle);
                self.cursor = save.cursor.unwrap_or(Hex::new(0, 0));
                self.gfx_cursor = Some(self.cursor);
                self.camera_col = save.camera_col;
                self.camera_row = save.camera_row;
                self.game = Some(state);
                self.screen = Screen::Playing;
                self.status_message = Some("Wczytano zapisaną bitwę!".to_string());
            }
            _ => {
                self.game = None;
                self.hq_mode = HqMode::Roster;
                self.hq_unit_idx = 0;
                self.hq_sub_idx = 0;
                self.screen = Screen::CampaignHQ;
                self.status_message = Some("Wczytano stan Sztabu Kampanii!".to_string());
            }
        }
    }

    pub fn current_campaign(&self) -> Option<&LoadedCampaign> {
        let idx = self
            .progress
            .as_ref()
            .map(|p| p.campaign_idx)
            .unwrap_or(self.selected_campaign);
        self.campaigns.get(idx)
    }

    pub fn current_scenario_idx(&self) -> usize {
        self.progress.as_ref().map(|p| p.scenario_idx).unwrap_or(0)
    }

    pub fn start_new_campaign(&mut self, campaign_idx: usize) {
        if let Some(camp) = self.campaigns.get(campaign_idx) {
            if camp.scenarios.is_empty() {
                return;
            }
            let start_idx = if self.dev_mode {
                self.selected_scenario.min(camp.scenarios.len() - 1)
            } else {
                0
            };
            self.progress = Some(CampaignProgress {
                campaign_idx,
                scenario_idx: start_idx,
                prestige: camp.scenarios[start_idx].player_prestige,
                core_army: Vec::new(),
                next_recruit_num: 1,
            });
            self.screen = Screen::Briefing;
        }
    }

    pub fn launch_current_battle(&mut self) {
        let Some(prog) = self.progress.clone() else {
            return;
        };
        let Some(camp) = self.campaigns.get(prog.campaign_idx).cloned() else {
            return;
        };
        if prog.scenario_idx >= camp.scenarios.len() {
            self.screen = Screen::MainMenu;
            return;
        }

        let core_opt = if prog.core_army.is_empty() {
            None
        } else {
            Some(prog.core_army.as_slice())
        };
        let mut state =
            GameState::new_with_core(camp, prog.scenario_idx, core_opt, Some(prog.prestige));
        state.enter_deployment_phase();

        let start_hex = state
            .units
            .iter()
            .find(|u| u.side == Side::Player)
            .map(|u| u.pos)
            .unwrap_or(Hex::new(0, 0));
        self.cursor = start_hex;
        self.gfx_cursor = Some(start_hex);
        self.camera_col = (start_hex.col - 3).max(0);
        self.camera_row = (start_hex.row - 2).max(0);
        self.selected_unit_id = None;
        self.reachable.clear();
        self.attackable_hexes.clear();
        self.status_message = None;
        self.game = Some(state);
        self.screen = Screen::Playing;
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        self.status_message = None;

        // Confirmation dialog intercepts all keys first
        if let Some(action) = self.confirm_dialog {
            match key.code {
                KeyCode::Char('t') | KeyCode::Char('T') | KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    self.confirm_dialog = None;
                    match action {
                        ConfirmAction::QuitApp => self.should_quit = true,
                        ConfirmAction::LeaveScenario => {
                            self.clear_ai_animation();
                            self.clear_selection();
                            self.go_to_main_menu();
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
            Screen::Playing => {
                self.handle_playing_key(key);
                self.gfx_cursor = Some(self.cursor);
            }
            Screen::PurchaseModal => self.handle_purchase_key(key),
            Screen::UpgradeModal => self.handle_upgrade_key(key),
            Screen::HelpModal => match key.code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => {
                    self.screen = Screen::Playing;
                }
                KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab | KeyCode::Enter | KeyCode::Char(' ') => {
                    self.help_page = (self.help_page + 1) % 7;
                }
                KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => {
                    self.help_page = (self.help_page + 6) % 7;
                }
                KeyCode::Char(c @ '1'..='7') => {
                    self.help_page = (c as u8 - b'1') as usize;
                }
                _ => {}
            },
            Screen::ScenarioEnd => self.handle_end_key(key),
        }
    }

    /// Returns true if the mouse event changed UI state and requires a redraw.
    pub fn handle_mouse(&mut self, mouse: MouseEvent) -> bool {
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
                    } else if !self.campaigns.is_empty() {
                        self.start_new_campaign(self.selected_campaign);
                    }
                    true
                }
                _ => false,
            },
            Screen::Briefing => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    self.launch_current_battle();
                    true
                } else if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Right)) {
                    if self.progress.as_ref().map(|p| p.scenario_idx > 0).unwrap_or(false) {
                        self.screen = Screen::CampaignHQ;
                    } else {
                        self.screen = Screen::MainMenu;
                    }
                    true
                } else {
                    false
                }
            }
            Screen::HelpModal => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) | MouseEventKind::ScrollDown => {
                    self.help_page = (self.help_page + 1) % 7;
                    true
                }
                MouseEventKind::ScrollUp => {
                    self.help_page = (self.help_page + 6) % 7;
                    true
                }
                MouseEventKind::Down(MouseButton::Right) => {
                    self.screen = Screen::Playing;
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
                MouseEventKind::Down(MouseButton::Right) => {
                    if self.hq_mode != HqMode::Roster {
                        self.hq_mode = HqMode::Roster;
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            },
            Screen::ScenarioEnd => {
                if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                    self.advance_after_battle();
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
                    self.start_new_campaign(self.selected_campaign);
                }
            }
            KeyCode::Char('w') | KeyCode::Char('L') | KeyCode::F(9) => {
                if self.save_summary.is_some() {
                    self.load_saved_game();
                } else {
                    self.status_message = Some("Brak zapisanej gry do wczytania.".to_string());
                }
            }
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
            _ => {}
        }
    }

    fn handle_hq_key(&mut self, key: KeyEvent) {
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
                KeyCode::Char('x') => self.hq_disband(),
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

    fn clamp_hq_sub_idx(&mut self) {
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
        if let Some(cu) = prog.core_army.get_mut(self.hq_unit_idx) {
            prog.prestige -= cost;
            cu.type_id = target_id;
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
        });
        self.hq_unit_idx = prog.core_army.len() - 1;
        self.status_message = Some(format!("Zwerbowano {} (-{} prestiżu).", name, cost));
        self.hq_mode = HqMode::Roster;
    }

    fn hq_disband(&mut self) {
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
                self.screen = Screen::HelpModal;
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
            KeyCode::F(9) | KeyCode::Char('L') => self.load_saved_game(),
            KeyCode::Char('a') => {
                self.air_layer = !self.air_layer;
                self.status_message = Some(if self.air_layer {
                    "Warstwa mapy: ✈  POWIETRZE (naciśnij [a], aby wrócić na Ziemię)".to_string()
                } else {
                    "Warstwa mapy: 🗺  ZIEMIA (naciśnij [a], aby przełączyć na Powietrze)".to_string()
                });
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
            KeyCode::Esc | KeyCode::Char('q') => {
                self.screen = Screen::MainMenu;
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
            self.screen = Screen::MainMenu;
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

    fn clear_selection(&mut self) {
        self.selected_unit_id = None;
        self.reachable.clear();
        self.transport_reachable.clear();
        self.attackable_hexes.clear();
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
                            self.clear_selection();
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
                self.selected_unit_id = Some(unit.id);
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
        self.cursor = pos;
        self.selected_unit_id = Some(uid);
        self.refresh_selection_overlays();
    }

    fn try_reinforce(&mut self, elite: bool) {
        let Some(uid) = self.selected_unit_id.or_else(|| {
            self.game
                .as_ref()
                .and_then(|g| g.unit_at(self.cursor))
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
                .and_then(|g| g.unit_at(self.cursor))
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
                .and_then(|g| g.unit_at(self.cursor))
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

    fn open_purchase_modal(&mut self) {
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
            let runner = AiTurnRunner::new(g);
            self.ai_runner = Some(runner);
            self.ai_banner = Some("Przeciwnik planuje manewry...".to_string());
            self.ai_next_step_at = Some(Instant::now() + Duration::from_millis(480));
        }
    }
}
