mod debug;
mod hq;
mod input;
#[cfg(test)]
mod save_tests;

pub use debug::DebugWindow;
use debug::DebugPreview;

use crate::ai::llm::LlmConfig;
use crate::ai::{AiKind, AiStepResult, AiTurnRunner};
use crate::data::LoadedCampaign;
use crate::game::{overstrength_step_cost, upgrade_cost, CoreUnit, GameState, ScenarioOutcome, Side};
use crate::gfx::{
    TileSet,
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

/// Number of chapters in the Commander's Handbook (`?`).
pub const HELP_CHAPTERS: usize = 7;

/// Clickable rows of a list drawn in the last frame: the rect covering the rows and the index of
/// the item shown in its first row (lists scroll, so row 0 is not always item 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListHit {
    pub rows: Rect,
    pub first: usize,
    /// Terminal rows taken by one item.
    pub per: u16,
}

impl ListHit {
    /// Index of the item under terminal cell (`col`, `row`), if the click landed on the list.
    pub fn item_at(&self, col: u16, row: u16) -> Option<usize> {
        let r = self.rows;
        (col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height)
            .then(|| self.first + ((row - r.y) / self.per.max(1)) as usize)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    QuitApp,
    LeaveScenario,
    /// Disband the selected core unit in the HQ (permanent: its experience is lost).
    DisbandUnit,
    /// Load the save over a battle or HQ in progress (its unsaved progress is lost).
    LoadGame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    MainMenu,
    CampaignHQ,
    Briefing,
    Playing,
    /// Start of a new campaign: introduction, difficulty and opponent.
    CampaignSetup,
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
    /// Chosen when the campaign starts.
    #[serde(default)]
    pub difficulty: crate::game::Difficulty,
    /// Computer opponent chosen when the campaign starts (`AiKind::id`).
    #[serde(default)]
    pub ai: Option<String>,
}

pub struct App {
    pub campaigns: Vec<LoadedCampaign>,
    pub dev_mode: bool,
    pub pixel_mode: bool,
    pub gfx_zoom_idx: usize,
    /// Visual set of the graphics-mode board (persisted in `saves/settings.toml`).
    pub tileset: TileSet,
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
    /// First visible line of the current Handbook chapter.
    pub help_scroll: usize,
    /// Largest useful `help_scroll` for the current chapter, written back by the renderer.
    pub help_scroll_max: std::cell::Cell<usize>,
    /// Screen the Handbook was opened from (and returns to when closed).
    pub help_return: Screen,
    /// Clickable picker list on top (modal, HQ choice list or Handbook chapters), set while drawing.
    pub pick_list: std::cell::Cell<Option<ListHit>>,
    /// Clickable HQ roster rows, set while drawing.
    pub roster_list: std::cell::Cell<Option<ListHit>>,
    /// Keycaps drawn in the last frame (topmost sheet only): a click on one acts like its key.
    pub buttons: std::cell::RefCell<Vec<(Rect, KeyCode)>>,
    /// Window preview (`--debug --okno=…`): what is shown, so F12 can move on to the next window.
    pub debug_preview: Option<DebugPreview>,
    pub confirm_dialog: Option<ConfirmAction>,
    pub status_message: Option<String>,
    pub save_summary: Option<String>,
    /// Where F5 writes and F9 reads the save (tests point it at a temporary file).
    pub save_path: std::path::PathBuf,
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
    /// The player asked to skip the enemy's animation: play its remaining actions at once.
    ai_skip: bool,
    /// Which AI commands the enemy.
    pub ai_kind: AiKind,
    /// Campaign start window: the campaign, the choices and which list has the focus (0 =
    /// difficulty, 1 = opponent).
    pub setup_campaign: usize,
    pub setup_difficulty: crate::game::Difficulty,
    pub setup_ai: AiKind,
    pub setup_focus: usize,
    /// How to reach the language model (for `AiKind::Llm`).
    pub llm_cfg: LlmConfig,
}

impl App {
    pub fn new(
        campaigns: Vec<LoadedCampaign>,
        dev_mode: bool,
        pixel_mode: bool,
        gfx_font_size: (u16, u16),
        gfx_protocol_label: &'static str,
    ) -> Self {
        let save_path = default_save_path();
        let save_summary = read_save_summary(&save_path);
        Self {
            campaigns,
            dev_mode,
            pixel_mode,
            gfx_zoom_idx: DEFAULT_ZOOM_IDX,
            tileset: crate::settings::Settings::load()
                .tileset
                .and_then(|id| TileSet::from_id(&id))
                .unwrap_or(TileSet::Staff),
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
            help_scroll: 0,
            help_scroll_max: std::cell::Cell::new(0),
            help_return: Screen::Playing,
            pick_list: std::cell::Cell::new(None),
            roster_list: std::cell::Cell::new(None),
            buttons: std::cell::RefCell::new(Vec::new()),
            debug_preview: None,
            confirm_dialog: None,
            status_message: None,
            save_summary,
            save_path,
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
            ai_skip: false,
            setup_campaign: 0,
            setup_difficulty: crate::settings::Settings::load()
                .difficulty
                .and_then(|d| crate::game::Difficulty::from_id(&d))
                .unwrap_or_default(),
            setup_ai: AiKind::default(),
            setup_focus: 0,
            ai_kind: crate::settings::Settings::load()
                .ai
                .and_then(|id| AiKind::from_id(&id))
                .unwrap_or_default(),
            llm_cfg: LlmConfig::default().with_transport(
                crate::settings::Settings::load()
                    .ai_acp
                    .filter(|c| !c.trim().is_empty())
                    .map(crate::ai::llm::Transport::Acp)
                    .unwrap_or_default(),
            ),
        }
    }

    /// Key of the keycap under terminal cell (`col`, `row`), if any.
    pub fn button_at(&self, col: u16, row: u16) -> Option<KeyCode> {
        self.buttons
            .borrow()
            .iter()
            .rev()
            .find(|(r, _)| col >= r.x && col < r.x + r.width && row >= r.y && row < r.y + r.height)
            .map(|(_, k)| *k)
    }

    /// Opens the Commander's Handbook over the current screen.
    pub fn open_help(&mut self) {
        if self.screen != Screen::HelpModal {
            self.help_return = self.screen;
        }
        self.help_scroll = 0;
        self.screen = Screen::HelpModal;
    }

    pub fn close_help(&mut self) {
        self.screen = self.help_return;
    }

    pub fn set_help_page(&mut self, page: usize) {
        self.help_page = page % HELP_CHAPTERS;
        self.help_scroll = 0;
    }

    pub fn scroll_help(&mut self, delta: i32) {
        let max = self.help_scroll_max.get() as i32;
        self.help_scroll = (self.help_scroll as i32 + delta).clamp(0, max) as usize;
    }

    /// Switches the board's visual set and remembers it for the next run.
    pub fn set_tileset(&mut self, t: TileSet) {
        self.tileset = t;
        let mut s = crate::settings::Settings::load();
        s.tileset = Some(t.id().to_string());
        if let Err(e) = s.save() {
            self.status_message = Some(format!("Nie udało się zapisać ustawień: {}", e));
        }
    }

    /// Chooses the computer opponent and remembers it for the next run.
    pub fn set_ai_kind(&mut self, kind: AiKind) {
        self.ai_kind = kind;
        let mut s = crate::settings::Settings::load();
        s.ai = Some(kind.id().to_string());
        if let Err(e) = s.save() {
            self.status_message = Some(format!("Nie udało się zapisać ustawień: {}", e));
        }
    }

    /// Chooses how the language-model commander reaches its model (an ACP agent command, or the
    /// Claude API when `None`) and remembers it.
    pub fn set_llm_transport(&mut self, acp: Option<String>) {
        let acp = acp.filter(|c| !c.trim().is_empty());
        self.llm_cfg.transport = acp.clone().map(crate::ai::llm::Transport::Acp).unwrap_or_default();
        let mut s = crate::settings::Settings::load();
        s.ai_acp = acp;
        if let Err(e) = s.save() {
            self.status_message = Some(format!("Nie udało się zapisać ustawień: {}", e));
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
        self.ai_skip = false;
        self.ai_next_step_at = None;
        self.ai_highlight_actor = None;
        self.ai_highlight_target = None;
        self.ai_highlight_is_attack = false;
        self.ai_banner = None;
    }

    /// Advances the animated enemy turn when its timer fires. Returns true if state changed and
    /// needs a redraw. While the AI is thinking (a language model has not answered yet) the banner
    /// says so and the runner is polled again shortly.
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
        let Some(g) = self.game.as_mut() else {
            return false;
        };
        // Skip invisible fog-of-war actions immediately; animate every visible one (unless skipping).
        loop {
            match runner.step(g) {
                AiStepResult::Action { actor_hex, target_hex, is_attack, visible, banner } => {
                    if visible && !self.ai_skip {
                        self.ai_highlight_actor = Some(actor_hex);
                        self.ai_highlight_target = target_hex;
                        self.ai_highlight_is_attack = is_attack;
                        self.ai_banner = Some(banner);
                        self.cursor = actor_hex;
                        let delay_ms = if is_attack { 2320 } else { 1440 };
                        self.ai_next_step_at = Some(Instant::now() + Duration::from_millis(delay_ms));
                        self.ai_runner = Some(runner);
                        return true;
                    }
                }
                AiStepResult::Waiting { banner } => {
                    let changed = self.ai_banner.as_deref() != Some(banner.as_str());
                    self.ai_banner = Some(banner);
                    self.ai_next_step_at = Some(Instant::now() + Duration::from_millis(150));
                    self.ai_runner = Some(runner);
                    return changed;
                }
                AiStepResult::Done => break,
            }
        }
        self.finish_enemy_turn(runner);
        true
    }

    /// Ends the enemy's turn once its AI is done: its notes go to the battle log.
    fn finish_enemy_turn(&mut self, mut runner: AiTurnRunner) {
        if let Some(g) = self.game.as_mut() {
            for note in runner.take_notes() {
                g.push_log(note);
            }
            g.end_enemy_turn();
        }
        self.clear_ai_animation();
        if let Some(g) = &self.game {
            if g.outcome != ScenarioOutcome::Ongoing {
                self.screen = Screen::ScenarioEnd;
            }
        }
    }

    /// Space / click during the enemy's turn: play the rest without animation. If the AI is still
    /// thinking, the rest is played as soon as it answers.
    fn skip_ai_animation(&mut self) {
        self.ai_skip = true;
        self.ai_next_step_at = None;
        self.ai_highlight_actor = None;
        self.ai_highlight_target = None;
        self.tick();
    }

    pub fn refresh_save_summary(&mut self) {
        self.save_summary = read_save_summary(&self.save_path);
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

        let path = self.save_path.clone();
        match write_save(&path, &save) {
            Ok(()) => {
                self.save_summary = read_save_summary(&path);
                self.status_message = Some(format!("Zapisano grę ({}).", path.display()));
            }
            Err(e) => {
                self.status_message = Some(format!("Błąd zapisu: {:#}", e));
            }
        }
    }

    /// F9 / Shift+L in a battle or the HQ: asks first, because the game in progress would be lost.
    pub fn request_load(&mut self) {
        if self.save_summary.is_none() && !self.save_path.exists() {
            self.status_message = Some("Brak zapisanej gry do wczytania.".to_string());
            return;
        }
        self.confirm_dialog = Some(ConfirmAction::LoadGame);
    }

    pub fn load_saved_game(&mut self) {
        let path = self.save_path.clone();
        let save = match read_save(&path) {
            Ok(s) => s,
            Err(e) => {
                self.status_message = Some(format!("Nie można wczytać zapisu: {:#}", e));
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
        let prog_difficulty = prog.difficulty;
        if let Some(kind) = prog.ai.as_deref().and_then(AiKind::from_id) {
            self.ai_kind = kind;
        }
        self.selected_campaign = camp_idx;
        self.progress = Some(prog);
        self.clear_selection();

        match (save.screen, save.battle) {
            (SavedScreen::InBattle, Some(battle)) if battle.scenario_index < camp.scenarios.len() => {
                let mut state = GameState::from_saved_state(camp, battle);
                state.apply_difficulty(prog_difficulty);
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

    /// Opens the start window for campaign `idx` (choices preset to the last ones used).
    pub fn open_campaign_setup(&mut self, idx: usize) {
        if self.campaigns.get(idx).map(|c| c.scenarios.is_empty()).unwrap_or(true) {
            return;
        }
        self.setup_campaign = idx;
        self.setup_ai = self.ai_kind;
        self.setup_focus = 0;
        self.screen = Screen::CampaignSetup;
    }

    /// Starts a campaign with the difficulty and opponent chosen in the start window.
    pub fn start_campaign_with(&mut self, campaign_idx: usize, difficulty: crate::game::Difficulty, ai: AiKind) {
        self.ai_kind = ai;
        self.start_new_campaign(campaign_idx);
        if let Some(p) = self.progress.as_mut() {
            p.difficulty = difficulty;
            p.ai = Some(ai.id().to_string());
        }
        let mut s = crate::settings::Settings::load();
        s.ai = Some(ai.id().to_string());
        s.difficulty = Some(difficulty.id().to_string());
        if let Err(e) = s.save() {
            self.status_message = Some(format!("Nie udało się zapisać ustawień: {}", e));
        }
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
                difficulty: crate::game::Difficulty::default(),
                ai: Some(self.ai_kind.id().to_string()),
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
        state.apply_difficulty(prog.difficulty);
        // A new battle: the language-model commander starts without plans from the previous one.
        self.llm_cfg.forget();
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

}
