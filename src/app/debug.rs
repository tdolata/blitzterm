//! Window preview for development (`--debug --okno=NAZWA`): opens any screen or popup straight
//! away, filled with sample data, and leaves it fully interactive. F12 moves on to the next window.

use super::*;

/// Every screen and popup that can be opened directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugWindow {
    Menu,
    CampaignSetup,
    Briefing,
    Hq,
    HqUpgrade,
    HqPurchase,
    HqTransport,
    Deployment,
    Battle,
    Purchase,
    Upgrade,
    Help(usize),
    EndMajor,
    EndMinor,
    EndDefeat,
    ConfirmQuit,
    ConfirmLeave,
    ConfirmDisband,
    ConfirmLoad,
}

impl DebugWindow {
    /// All windows in the order F12 walks through them.
    pub const ALL: [DebugWindow; 19] = [
        DebugWindow::Menu,
        DebugWindow::CampaignSetup,
        DebugWindow::Briefing,
        DebugWindow::Hq,
        DebugWindow::HqUpgrade,
        DebugWindow::HqPurchase,
        DebugWindow::HqTransport,
        DebugWindow::Deployment,
        DebugWindow::Battle,
        DebugWindow::Purchase,
        DebugWindow::Upgrade,
        DebugWindow::Help(1),
        DebugWindow::EndMajor,
        DebugWindow::EndMinor,
        DebugWindow::EndDefeat,
        DebugWindow::ConfirmQuit,
        DebugWindow::ConfirmLeave,
        DebugWindow::ConfirmDisband,
        DebugWindow::ConfirmLoad,
    ];

    pub fn id(self) -> String {
        match self {
            DebugWindow::Menu => "menu".into(),
            DebugWindow::CampaignSetup => "start-kampanii".into(),
            DebugWindow::Briefing => "odprawa".into(),
            DebugWindow::Hq => "sztab".into(),
            DebugWindow::HqUpgrade => "sztab-ulepszenie".into(),
            DebugWindow::HqPurchase => "sztab-werbunek".into(),
            DebugWindow::HqTransport => "sztab-transport".into(),
            DebugWindow::Deployment => "rozstawienie".into(),
            DebugWindow::Battle => "bitwa".into(),
            DebugWindow::Purchase => "werbunek".into(),
            DebugWindow::Upgrade => "ulepszenie".into(),
            DebugWindow::Help(1) => "pomoc".into(),
            DebugWindow::Help(n) => format!("pomoc:{}", n),
            DebugWindow::EndMajor => "wynik-wielkie".into(),
            DebugWindow::EndMinor => "wynik-zwyciestwo".into(),
            DebugWindow::EndDefeat => "wynik-porazka".into(),
            DebugWindow::ConfirmQuit => "wyjscie".into(),
            DebugWindow::ConfirmLeave => "powrot".into(),
            DebugWindow::ConfirmDisband => "rozwiazanie".into(),
            DebugWindow::ConfirmLoad => "wczytanie".into(),
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            DebugWindow::Menu => "Menu Główne",
            DebugWindow::CampaignSetup => "start kampanii: wprowadzenie, poziom trudności, przeciwnik",
            DebugWindow::Briefing => "odprawa przed bitwą",
            DebugWindow::Hq => "Sztab kampanii, ewidencja i karta oddziału",
            DebugWindow::HqUpgrade => "Sztab: wybór ulepszenia",
            DebugWindow::HqPurchase => "Sztab: werbunek do armii rdzeniowej",
            DebugWindow::HqTransport => "Sztab: zakup transportu",
            DebugWindow::Deployment => "bitwa w fazie rozstawienia",
            DebugWindow::Battle => "bitwa, tura 1, z zaznaczonym oddziałem",
            DebugWindow::Purchase => "werbunek w bitwie",
            DebugWindow::Upgrade => "ulepszenie oddziału w bitwie",
            DebugWindow::Help(_) => "Podręcznik dowódcy nad bitwą (pomoc:N = rozdział N, 1–7)",
            DebugWindow::EndMajor => "meldunek po bitwie: wielkie zwycięstwo",
            DebugWindow::EndMinor => "meldunek po bitwie: zwycięstwo",
            DebugWindow::EndDefeat => "meldunek po bitwie: porażka",
            DebugWindow::ConfirmQuit => "pytanie o wyjście z gry (nad menu)",
            DebugWindow::ConfirmLeave => "pytanie o powrót do menu (nad bitwą)",
            DebugWindow::ConfirmDisband => "pytanie o rozwiązanie oddziału (nad Sztabem)",
            DebugWindow::ConfirmLoad => "pytanie o wczytanie zapisu (nad bitwą)",
        }
    }

    pub fn parse(name: &str) -> Option<DebugWindow> {
        if let Some(n) = name.strip_prefix("pomoc:") {
            return n
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=HELP_CHAPTERS).contains(n))
                .map(DebugWindow::Help);
        }
        Self::ALL.iter().copied().find(|w| w.id() == name)
    }

    /// The list printed by `--okno=lista`.
    pub fn catalogue() -> String {
        Self::ALL
            .iter()
            .map(|w| format!("  {:<18} {}", w.id(), w.describe()))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn position(self) -> usize {
        let base = match self {
            DebugWindow::Help(_) => DebugWindow::Help(1),
            w => w,
        };
        Self::ALL.iter().position(|w| *w == base).unwrap_or(0)
    }
}

/// What the window preview was opened with, kept so F12 can open the next window the same way.
#[derive(Debug, Clone, Copy)]
pub struct DebugPreview {
    pub window: DebugWindow,
    pub campaign: usize,
    pub scenario: Option<usize>,
}

impl App {
    /// Opens `window` with sample data from campaign `campaign` (index) and battle `scenario`
    /// (0-based; by default the second battle, so the HQ has something to lead to).
    /// Returns a short note for the status line, or why the window cannot be shown.
    pub fn open_debug_window(&mut self, window: DebugWindow, campaign: usize, scenario: Option<usize>) -> Result<String, String> {
        self.debug_preview = Some(DebugPreview { window, campaign, scenario });
        self.confirm_dialog = None;
        self.status_message = None;
        self.clear_ai_animation();
        self.clear_selection();
        self.game = None;
        self.progress = None;
        self.hq_mode = HqMode::Roster;
        self.hq_sub_idx = 0;

        let camp = self
            .campaigns
            .get(campaign)
            .cloned()
            .ok_or_else(|| "Brak kampanii do podglądu.".to_string())?;
        if camp.scenarios.is_empty() {
            return Err(format!("Kampania „{}” nie ma żadnej bitwy.", camp.meta.id));
        }
        let sc = scenario.unwrap_or(1).min(camp.scenarios.len() - 1);
        self.selected_campaign = campaign;
        self.selected_scenario = sc;

        // Sample core army: the first battle's own forces, one veteran over strength with a
        // decoration and one badly worn unit, so every state of the roster is visible.
        let mut core = GameState::new(camp.clone(), 0, None).extract_core_army();
        if let Some(first) = core.first_mut() {
            first.strength = 12;
            first.experience = 320;
            first.heroes = vec![crate::game::HeroKind::Attack];
        }
        if let Some(u) = core.get_mut(1) {
            u.strength = 3;
        }
        self.progress = Some(CampaignProgress {
            campaign_idx: campaign,
            scenario_idx: sc,
            prestige: camp.scenarios[sc].player_prestige.max(400),
            core_army: core,
            next_recruit_num: 1,
            difficulty: crate::game::Difficulty::default(),
            ai: None,
        });
        self.hq_unit_idx = 0;

        let battle = |app: &mut App, deploy: bool| {
            app.launch_current_battle();
            if !deploy {
                if let Some(g) = app.game.as_mut() {
                    g.finish_deployment();
                }
            }
        };
        match window {
            DebugWindow::Menu => {
                self.progress = None;
                self.screen = Screen::MainMenu;
            }
            DebugWindow::CampaignSetup => {
                self.progress = None;
                self.open_campaign_setup(campaign);
            }
            DebugWindow::Briefing => self.screen = Screen::Briefing,
            DebugWindow::Hq | DebugWindow::HqUpgrade | DebugWindow::HqPurchase | DebugWindow::HqTransport => {
                self.screen = Screen::CampaignHQ;
                let mode = match window {
                    DebugWindow::HqUpgrade => HqMode::Upgrade,
                    DebugWindow::HqPurchase => HqMode::Purchase,
                    DebugWindow::HqTransport => HqMode::Transport,
                    _ => HqMode::Roster,
                };
                if mode != HqMode::Roster {
                    // Pick a unit for which the picker has something to offer.
                    let n = self.progress.as_ref().map(|p| p.core_army.len()).unwrap_or(0);
                    let has = |app: &App| match mode {
                        HqMode::Upgrade => !app.hq_current_upgrade_options().is_empty(),
                        HqMode::Transport => !app.hq_transport_options().is_empty(),
                        _ => true,
                    };
                    match (0..n).find(|&i| {
                        self.hq_unit_idx = i;
                        has(self)
                    }) {
                        Some(i) => self.hq_unit_idx = i,
                        None => {
                            self.hq_unit_idx = 0;
                            return Err(format!(
                                "W kampanii „{}” żaden oddział armii rdzeniowej nie ma tu nic do wyboru; wybierz inną --kampania.",
                                camp.meta.id
                            ));
                        }
                    }
                    self.hq_mode = mode;
                }
            }
            DebugWindow::Deployment => battle(self, true),
            DebugWindow::Battle | DebugWindow::Purchase | DebugWindow::Upgrade => {
                battle(self, false);
                if let Some(u) = self.game.as_ref().and_then(|g| g.units.iter().find(|u| u.side == Side::Player)) {
                    self.cursor = u.pos;
                    self.gfx_cursor = Some(u.pos);
                }
                match window {
                    DebugWindow::Battle => self.handle_key(KeyEvent::from(KeyCode::Enter)),
                    DebugWindow::Purchase => {
                        self.open_purchase_modal();
                        if self.screen != Screen::PurchaseModal {
                            return Err("W tej bitwie nie ma wolnego punktu mobilizacji (spróbuj innej --bitwa).".into());
                        }
                    }
                    _ => {
                        let g = self.game.as_ref().expect("battle launched");
                        let uid = g
                            .units
                            .iter()
                            .filter(|u| u.side == Side::Player)
                            .map(|u| u.id)
                            .find(|&id| !g.upgrade_options(id).is_empty())
                            .ok_or_else(|| "W tej bitwie żaden oddział nie może się teraz ulepszyć (spróbuj innej --bitwa).".to_string())?;
                        self.upgrade_unit_id = Some(uid);
                        self.upgrade_index = 0;
                        self.screen = Screen::UpgradeModal;
                    }
                }
            }
            DebugWindow::Help(n) => {
                battle(self, false);
                self.open_help();
                self.set_help_page(n.saturating_sub(1));
            }
            DebugWindow::EndMajor | DebugWindow::EndMinor | DebugWindow::EndDefeat => {
                battle(self, false);
                if let Some(g) = self.game.as_mut() {
                    g.outcome = match window {
                        DebugWindow::EndMajor => ScenarioOutcome::MajorVictory,
                        DebugWindow::EndMinor => ScenarioOutcome::MinorVictory,
                        _ => ScenarioOutcome::Defeat,
                    };
                }
                self.screen = Screen::ScenarioEnd;
            }
            DebugWindow::ConfirmQuit => {
                self.progress = None;
                self.screen = Screen::MainMenu;
                self.confirm_dialog = Some(ConfirmAction::QuitApp);
            }
            DebugWindow::ConfirmLeave => {
                battle(self, false);
                self.confirm_dialog = Some(ConfirmAction::LeaveScenario);
            }
            DebugWindow::ConfirmLoad => {
                battle(self, false);
                self.confirm_dialog = Some(ConfirmAction::LoadGame);
            }
            DebugWindow::ConfirmDisband => {
                self.screen = Screen::CampaignHQ;
                self.confirm_dialog = Some(ConfirmAction::DisbandUnit);
            }
        }
        Ok(format!(
            "Podgląd: {} ({}, bitwa {}). F12 następne okno.",
            window.describe(),
            camp.meta.id,
            sc + 1
        ))
    }

    /// F12 in the window preview: the next window from the catalogue, same campaign and battle.
    pub(super) fn debug_next_window(&mut self) {
        let Some(p) = self.debug_preview else { return };
        let mut i = p.window.position();
        // Skip windows the sample data cannot show, but never loop forever.
        for _ in 0..DebugWindow::ALL.len() {
            i = (i + 1) % DebugWindow::ALL.len();
            match self.open_debug_window(DebugWindow::ALL[i], p.campaign, p.scenario) {
                Ok(note) => {
                    self.status_message = Some(note);
                    return;
                }
                Err(_) => continue,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::load_all_campaigns;
    use std::path::Path;

    #[test]
    fn window_names_round_trip() {
        for w in DebugWindow::ALL {
            assert_eq!(DebugWindow::parse(&w.id()), Some(w));
        }
        assert_eq!(DebugWindow::parse("pomoc:5"), Some(DebugWindow::Help(5)));
        assert_eq!(DebugWindow::parse("pomoc:9"), None);
        assert_eq!(DebugWindow::parse("nic"), None);
    }

    /// Every window opens on the screen it promises (for the default sample campaign).
    #[test]
    fn every_window_opens() {
        let campaigns = load_all_campaigns(Path::new("campaigns")).expect("campaigns load");
        let idx = campaigns.iter().position(|c| c.meta.id == "napoleonic").unwrap_or(0);
        let mut app = App::new(campaigns, false, false, (8, 16), "Halfblocks");
        for w in DebugWindow::ALL {
            // Not every campaign has organic transport: any campaign that does will do.
            let res = if w == DebugWindow::HqTransport {
                (0..app.campaigns.len())
                    .map(|c| app.open_debug_window(w, c, None))
                    .find(|r| r.is_ok())
                    .unwrap_or(Err("no campaign with transport".into()))
            } else {
                app.open_debug_window(w, idx, None)
            };
            assert!(res.is_ok(), "{}: {:?}", w.id(), res);
            let expected = match w {
                DebugWindow::Menu | DebugWindow::ConfirmQuit => Screen::MainMenu,
                DebugWindow::Briefing => Screen::Briefing,
                DebugWindow::CampaignSetup => Screen::CampaignSetup,
                DebugWindow::Hq | DebugWindow::HqUpgrade | DebugWindow::HqPurchase | DebugWindow::HqTransport | DebugWindow::ConfirmDisband => Screen::CampaignHQ,
                DebugWindow::Deployment | DebugWindow::Battle | DebugWindow::ConfirmLeave | DebugWindow::ConfirmLoad => Screen::Playing,
                DebugWindow::Purchase => Screen::PurchaseModal,
                DebugWindow::Upgrade => Screen::UpgradeModal,
                DebugWindow::Help(_) => Screen::HelpModal,
                DebugWindow::EndMajor | DebugWindow::EndMinor | DebugWindow::EndDefeat => Screen::ScenarioEnd,
            };
            assert_eq!(app.screen, expected, "{}", w.id());
        }
        app.open_debug_window(DebugWindow::Battle, idx, None).unwrap();
        assert!(app.selected_unit_id.is_some(), "battle preview selects a unit");
        app.open_debug_window(DebugWindow::Deployment, idx, None).unwrap();
        assert!(app.game.as_ref().unwrap().deployment_phase);
    }
}
