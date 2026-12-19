//! Language-model commander ("llm"): each turn Claude reads the situation and gives every unit an
//! order (attack whom, go where, hold, fall back, resupply); the tactical AI carries the orders
//! out, so no illegal move is possible and units without an order still act sensibly.
//!
//! The request runs on a worker thread while the battle screen shows that the enemy is planning.
//! If Claude cannot be reached (no credentials, no network, a refusal, a timeout), the tactical AI
//! plays that turn on its own and the battle log says why.
//!
//! The model receives the same knowledge the tactical AI has. The stable part of the prompt (rules,
//! map, unit types) is cached between turns; only the current situation changes.

use super::tactical::{Intent, TacticalTurn};
use super::{opponent, AiStepResult};
use crate::data::TerrainType;
use crate::game::{GameState, Side};
use crate::hex::Hex;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Model used unless the player chooses another (`--ai-model`).
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
/// How long the enemy may think before the tactical AI takes over that turn.
const TIMEOUT: Duration = Duration::from_secs(150);
/// How many of its own recent plans the commander is reminded of.
const MEMORY: usize = 3;

/// How to reach the language model, plus the commander's memory of its recent plans.
#[derive(Debug, Clone)]
pub struct LlmConfig {
    /// How the commander reaches the model.
    pub transport: Transport,
    pub model: String,
    /// Reasoning effort: `low`, `medium`, `high`.
    pub effort: String,
    memory: Arc<Mutex<Vec<String>>>,
    /// Requests made and tokens used so far (shared by every clone of this config).
    pub usage: Arc<Mutex<LlmUsage>>,
}

/// Running totals of the commander's requests.
#[derive(Debug, Clone, Copy, Default)]
pub struct LlmUsage {
    pub calls: u64,
    pub failures: u64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
}

/// The way to the language model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Transport {
    /// The Claude API, through the official SDK (needs API credits in the Claude Console).
    #[default]
    Api,
    /// An agent speaking the Agent Client Protocol, started by this command line (for example
    /// `claude-agent-acp`, `gemini --acp`, `agy acp`); it uses that agent's own sign-in.
    Acp(String),
}

impl Transport {
    /// Short name for the battle screen: "Claude" for the API, the agent program for ACP.
    pub fn label(&self) -> String {
        match self {
            Transport::Api => "Claude".to_string(),
            Transport::Acp(cmd) => cmd
                .split_whitespace()
                .next()
                .and_then(|p| std::path::Path::new(p).file_name())
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_else(|| "agent ACP".to_string()),
        }
    }
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            transport: Transport::Api,
            model: DEFAULT_MODEL.to_string(),
            effort: "medium".to_string(),
            memory: Arc::default(),
            usage: Arc::default(),
        }
    }
}

impl LlmConfig {
    /// The same settings reaching the model another way.
    pub fn with_transport(self, transport: Transport) -> Self {
        Self { transport, ..self }
    }

    /// The same model, effort and usage counter, with a memory of its own (a separate game).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn with_own_memory(&self) -> Self {
        Self { memory: Arc::default(), ..self.clone() }
    }

    /// Forgets earlier plans (a new battle).
    pub fn forget(&self) {
        if let Ok(mut m) = self.memory.lock() {
            m.clear();
        }
    }
}

/// The commander's reply.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
pub struct Orders {
    /// The plan for this turn in two or three sentences (kept as the commander's memory).
    pub plan: String,
    /// Unit type id to recruit this turn, or null to recruit nothing.
    pub recruit: Option<String>,
    /// One order per own unit that should do something specific; units left out act on their own.
    pub orders: Vec<Order>,
}

#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
pub struct Order {
    pub unit_id: u32,
    pub action: Action,
    /// For `attack`: id of the enemy unit to attack.
    pub target_unit_id: Option<u32>,
    /// For `move`: the destination hex.
    pub target_col: Option<i32>,
    pub target_row: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Attack,
    Move,
    Hold,
    Retreat,
    Resupply,
    Auto,
}

enum State {
    Thinking { rx: Receiver<Result<Orders, String>>, since: Instant },
    Acting(Box<TacticalTurn>),
}

pub struct LlmTurn {
    side: Side,
    state: State,
    cfg: LlmConfig,
    notes: Vec<String>,
}

impl LlmTurn {
    pub fn start(game: &GameState, side: Side, cfg: &LlmConfig) -> Self {
        let (system, situation) = prompt(game, side, cfg);
        let (tx, rx) = mpsc::channel();
        let model = cfg.model.clone();
        let effort = cfg.effort.clone();
        let usage = cfg.usage.clone();
        let transport = cfg.transport.clone();
        std::thread::spawn(move || {
            let answer = match &transport {
                Transport::Api => ask(&model, &effort, system, situation, &usage),
                Transport::Acp(command) => ask_acp(command, system, situation, &usage),
            };
            if answer.is_err() {
                if let Ok(mut u) = usage.lock() {
                    u.failures += 1;
                }
            }
            let _ = tx.send(answer);
        });
        Self {
            side,
            state: State::Thinking { rx, since: Instant::now() },
            cfg: cfg.clone(),
            notes: Vec::new(),
        }
    }

    /// A turn whose answer arrives through `rx` (tests: no request is sent).
    #[cfg(test)]
    fn from_channel(side: Side, cfg: &LlmConfig, rx: Receiver<Result<Orders, String>>) -> Self {
        Self { side, state: State::Thinking { rx, since: Instant::now() }, cfg: cfg.clone(), notes: Vec::new() }
    }

    pub fn step(&mut self, game: &mut GameState) -> AiStepResult {
        if let State::Thinking { rx, since } = &self.state {
            let answer = match rx.try_recv() {
                Ok(answer) => answer,
                Err(TryRecvError::Empty) if since.elapsed() < TIMEOUT => {
                    return AiStepResult::Waiting {
                        banner: format!(
                            "Sztab przeciwnika ({}) planuje turę… {} s",
                            self.cfg.transport.label(),
                            since.elapsed().as_secs()
                        ),
                    };
                }
                Err(TryRecvError::Empty) => Err(format!("brak odpowiedzi w ciągu {} s", TIMEOUT.as_secs())),
                Err(TryRecvError::Disconnected) => Err("połączenie przerwane".to_string()),
            };
            let turn = match answer {
                Ok(orders) => {
                    let (intents, recruit) = intents_from(game, self.side, &orders);
                    self.notes.push(format!(
                        "Dowódca przeciwnika ({}) wydał {} rozkazów.",
                        self.cfg.transport.label(),
                        intents.len()
                    ));
                    if let Ok(mut m) = self.cfg.memory.lock() {
                        m.push(format!("Tura {}: {}", game.turn, orders.plan.trim()));
                        let excess = m.len().saturating_sub(MEMORY);
                        m.drain(..excess);
                    }
                    TacticalTurn::with_orders(self.side, intents, recruit)
                }
                Err(why) => {
                    self.notes.push(format!("Dowódca LLM niedostępny ({}); turę rozegrało AI taktyczne.", why));
                    TacticalTurn::new(game, self.side)
                }
            };
            self.state = State::Acting(Box::new(turn));
        }
        match &mut self.state {
            State::Acting(turn) => turn.step(game),
            State::Thinking { .. } => unreachable!("answer handled above"),
        }
    }

    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }
}

/// Turns the commander's orders into intents for the tactical AI, dropping orders for units that
/// are not its own and targets that do not exist.
fn intents_from(game: &GameState, side: Side, orders: &Orders) -> (HashMap<u32, Intent>, Option<String>) {
    let own = |id: u32| game.unit_by_id(id).is_some_and(|u| u.side == side && u.strength > 0);
    let foe = |id: u32| game.unit_by_id(id).is_some_and(|u| u.side == opponent(side) && u.strength > 0);
    let mut intents = HashMap::new();
    for o in &orders.orders {
        if !own(o.unit_id) {
            continue;
        }
        let intent = match o.action {
            Action::Attack => match o.target_unit_id {
                Some(t) if foe(t) => Intent::Attack(t),
                _ => Intent::Auto,
            },
            Action::Move => match (o.target_col, o.target_row) {
                (Some(c), Some(r)) if game.in_bounds(Hex::new(c, r)) => Intent::MoveTo(Hex::new(c, r)),
                _ => Intent::Auto,
            },
            Action::Hold => Intent::Hold,
            Action::Retreat => Intent::Retreat,
            Action::Resupply => Intent::Resupply,
            Action::Auto => Intent::Auto,
        };
        intents.insert(o.unit_id, intent);
    }
    let recruit = orders
        .recruit
        .clone()
        .filter(|id| game.purchasable_units(side).iter().any(|t| &t.id == id));
    (intents, recruit)
}

/// Asks Claude for this turn's orders (runs on a worker thread).
fn ask(model: &str, effort: &str, system: String, situation: String, usage: &Mutex<LlmUsage>) -> Result<Orders, String> {
    use anthropic::types::beta::messages::{
        BetaCacheControlEphemeral, BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat, BetaMessageParam,
        BetaOutputConfig, BetaTextBlockParam, MessageCreateParams,
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async move {
        let client = anthropic::Client::from_env().map_err(|e| format!("brak danych logowania do API Claude: {e}"))?;
        let effort = match effort {
            "low" => BetaEffortLevel::Low,
            "high" => BetaEffortLevel::High,
            _ => BetaEffortLevel::Medium,
        };
        let mut params = MessageCreateParams::new(model, [BetaMessageParam::user(situation)], 16000)
            .system([BetaTextBlockParam::new(system).cache_control(BetaCacheControlEphemeral::new())])
            .output_config(BetaOutputConfig::new().format(BetaJsonOutputFormat::for_type::<Orders>()).effort(effort));
        // A refused request is retried on a fallback model by the server, where the model supports it.
        if supports_server_fallbacks(model) {
            params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default);
        }
        let message = client.beta().messages().create(params).await.map_err(|e| e.to_string())?;
        if let Ok(mut u) = usage.lock() {
            u.calls += 1;
            u.input_tokens += message.usage.input_tokens;
            u.output_tokens += message.usage.output_tokens;
            u.cache_read_tokens += message.usage.cache_read_input_tokens.unwrap_or(0);
            u.cache_write_tokens += message.usage.cache_creation_input_tokens.unwrap_or(0);
        }
        message.parse_output::<Orders>().map_err(|e| e.to_string())
    })
}

/// Asks an agent over the Agent Client Protocol for this turn's orders (runs on a worker thread).
/// The agent is started for this request in an empty temporary directory, asked for a JSON reply
/// only, and every permission it asks for is refused: it only reads and answers.
fn ask_acp(command: &str, system: String, situation: String, usage: &Mutex<LlmUsage>) -> Result<Orders, String> {
    use agent_client_protocol::schema::ProtocolVersion;
    use agent_client_protocol::v1::schema::InitializeRequest;
    use agent_client_protocol::v1::{ConnectionTo, SessionSetup};
    use agent_client_protocol::{AcpAgent, Agent, Client};
    use std::str::FromStr;

    // A fresh empty directory for this request (several may run at once), removed afterwards.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let workdir = std::env::temp_dir().join(format!("blitzterm-acp-{}-{}", std::process::id(), n));
    std::fs::create_dir_all(&workdir).map_err(|e| format!("nie można utworzyć katalogu agenta: {e}"))?;
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(workdir.clone());
    let agent = AcpAgent::from_str(command).map_err(|e| format!("niepoprawne polecenie agenta ACP „{command}”: {e}"))?;
    let prompt = acp_prompt(&system, &situation);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let reply = runtime
        .block_on(async move {
            Client
                .v1()
                .connect_with(agent, async |cx: ConnectionTo<Agent>| {
                    cx.send_request(InitializeRequest::new(ProtocolVersion::V1)).block_task().await?;
                    cx.build_session(&workdir)
                        .block_task()
                        .run_until(async |SessionSetup { mut session, .. }| {
                            session.send_prompt(prompt)?;
                            // Answers permission requests with an error, i.e. refuses them.
                            session.read_to_string().await
                        })
                        .await
                })
                .await
        })
        .map_err(|e| format!("agent ACP „{command}”: {e}"))?;
    if let Ok(mut u) = usage.lock() {
        u.calls += 1;
    }
    parse_orders(&reply)
}

/// The prompt for an ACP agent: the same briefing as for the API, plus the reply format spelled
/// out (an agent has no structured-output switch).
fn acp_prompt(system: &str, situation: &str) -> String {
    format!(
        "{system}\n\n{situation}\n\n\
         WAŻNE: nie używaj żadnych narzędzi, nie czytaj ani nie zapisuj plików, nie uruchamiaj poleceń. \
         Odpowiedz WYŁĄCZNIE jednym obiektem JSON, bez komentarzy i bez bloku kodu, w tym formacie:\n\
         {{\"plan\": \"plan na tę turę w 2-3 zdaniach\", \"recruit\": null, \"orders\": [\
         {{\"unit_id\": 12, \"action\": \"attack\", \"target_unit_id\": 31, \"target_col\": null, \"target_row\": null}}, \
         {{\"unit_id\": 14, \"action\": \"move\", \"target_unit_id\": null, \"target_col\": 9, \"target_row\": 4}}]}}\n\
         \"action\" to jedno z: attack, move, hold, retreat, resupply, auto. \"recruit\" to id typu oddziału albo null."
    )
}

/// Reads the orders from an agent's text reply: the first JSON object in it (a code fence or a
/// sentence around it is tolerated).
fn parse_orders(reply: &str) -> Result<Orders, String> {
    let start = reply.find('{').ok_or_else(|| format!("odpowiedź bez rozkazów: {}", excerpt(reply)))?;
    let end = reply.rfind('}').filter(|&e| e > start).ok_or_else(|| format!("niepełna odpowiedź: {}", excerpt(reply)))?;
    serde_json::from_str::<Orders>(&reply[start..=end]).map_err(|e| format!("rozkazy w złym formacie ({e}): {}", excerpt(reply)))
}

fn excerpt(s: &str) -> String {
    let t: String = s.trim().chars().take(120).collect();
    if s.trim().chars().count() > 120 {
        format!("{t}…")
    } else {
        t
    }
}

/// Models that accept the server-side refusal fallback (`fallbacks`); Haiku does not.
fn supports_server_fallbacks(model: &str) -> bool {
    ["claude-opus-5", "claude-fable-5", "claude-mythos-5", "claude-sonnet-5-5"]
        .iter()
        .any(|p| model.starts_with(p))
}

/// Builds the prompt: a stable part (rules, map, unit types — cached between turns) and the
/// current situation.
pub fn prompt(game: &GameState, side: Side, cfg: &LlmConfig) -> (String, String) {
    let foe = opponent(side);
    let theme = game.active_theme();
    let faction = |s: Side| match s {
        Side::Player => &game.campaign.meta.player_faction,
        Side::Enemy => &game.campaign.meta.enemy_faction,
    };
    let (me, them) = (faction(side), faction(foe));
    let mut sys = String::new();
    sys.push_str(&format!(
        "Jesteś dowódcą strony „{}” w turowej grze operacyjnej na mapie heksagonalnej. Przeciwnik: „{}”.\n\
         Bitwa: {} ({}, {}).\n\n",
        me.name, them.name, game.scenario.name, game.scenario.date, game.scenario.location
    ));
    let victory = if side == Side::Player {
        "Wygrywasz, zajmując WSZYSTKIE cele zwycięstwa przed końcem limitu tur (wcześniej = wielkie zwycięstwo) albo niszcząc wszystkie oddziały wroga."
    } else {
        "Przeciwnik musi zająć WSZYSTKIE cele zwycięstwa przed limitem tur. Wygrywasz, utrzymując choćby jeden cel do końca albo niszcząc jego armię. Odbicie celu zmusza go do ponownego szturmu."
    };
    sys.push_str(&format!("Zwycięstwo: {}\n\n", victory));
    sys.push_str(
        "Zasady (skrót):\n\
         - Każdy oddział ma w turze jeden ruch i jeden atak, w dowolnej kolejności.\n\
         - Atak z dystansu (zasięg ≥ 2) nie wywołuje kontrataku, zdejmuje okopanie i przygważdża cel; artyleria strzela przed szturmem.\n\
         - Obrońca dostaje premię terenu i okopania; okopuje się, gdy nie rusza się w turze.\n\
         - Wejście obok wroga kończy ruch (strefa kontroli). Rzeka zatrzymuje ruch.\n\
         - Siła 1–15; oddział o niskiej sile łatwo zniszczyć. Bez amunicji oddział nie walczy.\n\
         - Odległość mierzysz w heksach; współrzędne to (kolumna, wiersz).\n\n",
    );
    sys.push_str("Mapa (wiersz po wierszu, znak = teren):\n");
    for (r, line) in game.scenario.map.iter().enumerate() {
        sys.push_str(&format!("{:>3} {}\n", r, line));
    }
    let legend: Vec<String> = [
        ('.', TerrainType::Clear),
        ('f', TerrainType::Forest),
        ('h', TerrainType::Hill),
        ('m', TerrainType::Mountain),
        ('t', TerrainType::Town),
        ('C', TerrainType::City),
        ('F', TerrainType::Fort),
        ('r', TerrainType::River),
        ('=', TerrainType::Bridge),
        ('s', TerrainType::Swamp),
        ('+', TerrainType::Road),
        ('~', TerrainType::Water),
        ('A', TerrainType::Airfield),
    ]
    .iter()
    .map(|(c, t)| format!("{} {} (obrona {:+})", c, t.name_for(theme), t.defense_bonus()))
    .collect();
    sys.push_str(&format!("Legenda: {}\n\n", legend.join(", ")));
    sys.push_str("Typy oddziałów (id: nazwa, klasa, atak miękki/twardy, obrona otwarta/bliska, ruch, zasięg, koszt):\n");
    let mut types: Vec<&crate::data::UnitType> = game.campaign.unit_list.iter().collect();
    types.sort_by(|a, b| a.id.cmp(&b.id));
    for t in types {
        sys.push_str(&format!(
            "- {}: {}, {}, {}/{}, {}/{}, ruch {}, zasięg {}, koszt {}{}\n",
            t.id,
            t.name,
            t.class.label_for(theme).to_lowercase(),
            t.soft_attack,
            t.hard_attack,
            t.defense,
            t.close_defense,
            t.movement,
            t.range,
            t.cost,
            if t.is_hard_target { ", cel ciężki" } else { "" }
        ));
    }
    sys.push_str(
        "\nOdpowiadasz rozkazami w JSON: krótki plan, opcjonalny werbunek (id typu, na który cię stać) i rozkazy \
         dla oddziałów: attack (target_unit_id), move (target_col, target_row), hold, retreat, resupply, auto. \
         Rozkazy wykonuje oficer taktyczny: dobiera drogę i pole ataku, więc wskazuj cele i kierunki, nie trasy. \
         Oddziały bez rozkazu działają same.\n",
    );

    // Current situation.
    let mut s = String::new();
    s.push_str(&format!(
        "Tura {} z {} (wielkie zwycięstwo przeciwnika możliwe do tury {}). Pogoda: {}.\n",
        game.turn,
        game.max_turns,
        game.major_victory_turns,
        game.weather.label_for(theme)
    ));
    let prestige = if side == Side::Player { game.player_prestige } else { game.enemy_prestige };
    s.push_str(&format!("Twój prestiż: {}.\n\n", prestige));
    s.push_str("Cele:\n");
    let mut objs: Vec<_> = game.objectives.values().collect();
    objs.sort_by_key(|o| (o.pos.row, o.pos.col));
    for o in objs {
        let owner = match o.owner {
            Some(x) if x == side => "twój",
            Some(_) => "wroga",
            None => "neutralny",
        };
        let kind = match (o.is_victory_hex, o.is_deploy_hex) {
            (true, true) => "cel zwycięstwa, punkt mobilizacji",
            (true, false) => "cel zwycięstwa",
            (false, true) => "punkt mobilizacji",
            _ => "punkt",
        };
        s.push_str(&format!("- {} ({}, {}): {}, {}\n", o.name, o.pos.col, o.pos.row, kind, owner));
    }
    let unit_line = |u: &crate::game::Unit| {
        let t = game.unit_type(&u.type_id);
        format!(
            "id {} {} [{}] ({}, {}) siła {} amunicja {}{}{}",
            u.id,
            u.name,
            t.id,
            u.pos.col,
            u.pos.row,
            u.strength,
            u.ammo,
            if u.entrenchment > 0 { format!(" okopanie {}", u.entrenchment) } else { String::new() },
            if u.embarked { " w transporcie" } else { "" }
        )
    };
    s.push_str("\nTwoje oddziały:\n");
    let mut own: Vec<_> = game.units.iter().filter(|u| u.side == side && u.strength > 0).collect();
    own.sort_by_key(|u| u.id);
    // The player's commander sees only what the player sees (fog of war); the enemy's commander
    // knows every position, like the other computer opponents.
    let fog = side == Side::Player && game.fow_enabled;
    let foes: Vec<_> = game
        .units
        .iter()
        .filter(|u| u.side == foe && u.strength > 0)
        .filter(|u| !fog || game.visible_hexes.contains(&u.pos))
        .collect();
    for u in &own {
        let in_range: Vec<String> = game.attackable_targets(u.id).iter().map(|id| id.to_string()).collect();
        let nearest = foes
            .iter()
            .min_by_key(|f| (u.pos.distance(f.pos), f.id))
            .map(|f| format!("najbliższy wróg id {} w odległości {}", f.id, u.pos.distance(f.pos)))
            .unwrap_or_default();
        s.push_str(&format!(
            "- {}; w zasięgu ataku teraz: {}; {}\n",
            unit_line(u),
            if in_range.is_empty() { "nikt".to_string() } else { in_range.join(", ") },
            nearest
        ));
    }
    s.push_str(if fog { "\nOddziały wroga widoczne teraz (reszta kryje się we mgle wojny):\n" } else { "\nOddziały wroga:\n" });
    let mut foes_sorted = foes.clone();
    foes_sorted.sort_by_key(|u| u.id);
    for u in foes_sorted {
        s.push_str(&format!("- {}\n", unit_line(u)));
    }
    let purchasable: Vec<String> = game
        .purchasable_units(side)
        .iter()
        .filter(|t| t.cost <= prestige)
        .map(|t| t.id.clone())
        .collect();
    if !purchasable.is_empty() && !game.available_deploy_hexes(side).is_empty() {
        s.push_str(&format!("\nMożesz zwerbować: {}.\n", purchasable.join(", ")));
    }
    if let Ok(m) = cfg.memory.lock() {
        if !m.is_empty() {
            s.push_str("\nTwoje poprzednie plany:\n");
            for p in m.iter() {
                s.push_str(&format!("- {}\n", p));
            }
        }
    }
    s.push_str("\nWydaj rozkazy na tę turę.");
    (sys, s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::load_all_campaigns;
    use std::path::Path;

    fn battle() -> GameState {
        let campaigns = load_all_campaigns(Path::new("campaigns")).expect("campaigns load");
        let mut g = GameState::new(campaigns[0].clone(), 0, None);
        g.finish_deployment();
        g
    }

    /// The prompt names every own and enemy unit and every objective.
    #[test]
    fn prompt_describes_the_situation() {
        let g = battle();
        let (sys, situation) = prompt(&g, Side::Enemy, &LlmConfig::default());
        assert!(sys.contains(&g.scenario.name));
        for u in g.units.iter().filter(|u| u.strength > 0) {
            assert!(situation.contains(&format!("id {} ", u.id)), "unit {} missing", u.id);
        }
        for o in g.objectives.values() {
            assert!(situation.contains(&o.name));
        }
    }

    /// The player's commander only learns about enemies the player can see.
    #[test]
    fn player_prompt_respects_fog() {
        let mut g = battle();
        g.fow_enabled = true;
        g.recompute_visibility();
        let hidden: Vec<u32> = g
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy && u.strength > 0 && !g.visible_hexes.contains(&u.pos))
            .map(|u| u.id)
            .collect();
        assert!(!hidden.is_empty(), "the test battle starts with hidden enemies");
        let (_, situation) = prompt(&g, Side::Player, &LlmConfig::default());
        for id in hidden {
            assert!(!situation.contains(&format!("id {} ", id)), "hidden enemy {} leaked", id);
        }
        let (_, enemy_view) = prompt(&g, Side::Enemy, &LlmConfig::default());
        assert!(g.units.iter().filter(|u| u.strength > 0).all(|u| enemy_view.contains(&format!("id {} ", u.id))));
    }

    /// Orders become intents; orders for the wrong side, unknown targets or hexes are dropped.
    #[test]
    fn orders_map_to_intents_safely() {
        let g = battle();
        let enemy = g.units.iter().find(|u| u.side == Side::Enemy).unwrap().id;
        let player = g.units.iter().find(|u| u.side == Side::Player).unwrap().id;
        let orders = Orders {
            plan: "test".into(),
            recruit: Some("nie_ma_takiego".into()),
            orders: vec![
                Order { unit_id: enemy, action: Action::Attack, target_unit_id: Some(player), target_col: None, target_row: None },
                Order { unit_id: player, action: Action::Hold, target_unit_id: None, target_col: None, target_row: None },
            ],
        };
        let (intents, recruit) = intents_from(&g, Side::Enemy, &orders);
        assert_eq!(intents.get(&enemy), Some(&Intent::Attack(player)));
        assert!(!intents.contains_key(&player), "orders for the other side are ignored");
        assert_eq!(recruit, None, "unknown unit types are not recruited");
        let bad = Orders {
            plan: String::new(),
            recruit: None,
            orders: vec![Order { unit_id: enemy, action: Action::Move, target_unit_id: None, target_col: Some(999), target_row: Some(999) }],
        };
        assert_eq!(intents_from(&g, Side::Enemy, &bad).0.get(&enemy), Some(&Intent::Auto));
    }

    /// While the model thinks the turn waits; its orders are then carried out, and an error hands
    /// the turn to the tactical AI with a note in the log. No request is sent here.
    #[test]
    fn turn_waits_then_acts_or_falls_back() {
        let cfg = LlmConfig::default();
        for answer in [Err("test".to_string()), Ok(Orders { plan: "Trzymać cele.".into(), recruit: None, orders: vec![] })] {
            let mut g = battle();
            g.end_player_turn();
            let (tx, rx) = mpsc::channel();
            let mut turn = LlmTurn::from_channel(Side::Enemy, &cfg, rx);
            assert!(matches!(turn.step(&mut g), AiStepResult::Waiting { .. }));
            let failed = answer.is_err();
            tx.send(answer).unwrap();
            let mut steps = 0;
            while !matches!(turn.step(&mut g), AiStepResult::Done) {
                steps += 1;
                assert!(steps < 500, "the turn ends");
            }
            let notes = turn.take_notes();
            assert_eq!(notes.len(), 1);
            assert_eq!(notes[0].contains("niedostępny"), failed, "{:?}", notes);
        }
        assert_eq!(cfg.memory.lock().unwrap().len(), 1, "the plan is remembered");
        cfg.forget();
        assert!(cfg.memory.lock().unwrap().is_empty());
    }

    /// One real request (paid): `BLITZ_LLM_PLAYTEST=1 BLITZ_LLM_MODEL=… cargo test llm_smoke -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn llm_smoke() {
        if std::env::var("BLITZ_LLM_PLAYTEST").as_deref() != Ok("1") {
            println!("Wysyła płatne zapytanie. Uruchom z BLITZ_LLM_PLAYTEST=1.");
            return;
        }
        let mut cfg = LlmConfig::default();
        if let Ok(m) = std::env::var("BLITZ_LLM_MODEL") {
            cfg.model = m;
        }
        let mut g = battle();
        let started = Instant::now();
        let mut turn = LlmTurn::start(&g, Side::Player, &cfg);
        while !matches!(turn.step(&mut g), AiStepResult::Done) {
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("{}: {:?} w {:.1} s; {:?}", cfg.model, turn.take_notes(), started.elapsed().as_secs_f64(), cfg.usage.lock().unwrap());
    }

    /// An agent's text reply becomes orders, with or without a code fence around the JSON;
    /// a reply without orders is an error that names it.
    #[test]
    fn acp_reply_parsing() {
        let json = r#"{"plan":"Naprzód.","recruit":null,"orders":[{"unit_id":3,"action":"hold","target_unit_id":null,"target_col":null,"target_row":null}]}"#;
        for reply in [json.to_string(), format!("Oto rozkazy:\n```json\n{json}\n```")] {
            let o = parse_orders(&reply).expect("parses");
            assert_eq!(o.orders.len(), 1);
            assert_eq!(o.orders[0].action, Action::Hold);
        }
        assert!(parse_orders("Nie mogę.").unwrap_err().contains("bez rozkazów"));
        assert!(parse_orders("{\"plan\": 1}").is_err());
        assert_eq!(Transport::Acp("/usr/bin/gemini --acp".into()).label(), "gemini");
        assert_eq!(Transport::Api.label(), "Claude");
    }

    /// One real ACP exchange (uses the agent's own sign-in):
    /// `BLITZ_ACP="claude-agent-acp" cargo test acp_smoke -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn acp_smoke() {
        let Ok(command) = std::env::var("BLITZ_ACP") else {
            println!("Podaj polecenie agenta w BLITZ_ACP, np. BLITZ_ACP=claude-agent-acp.");
            return;
        };
        let cfg = LlmConfig::default().with_transport(Transport::Acp(command));
        let mut g = battle();
        let started = Instant::now();
        let mut turn = LlmTurn::start(&g, Side::Player, &cfg);
        while !matches!(turn.step(&mut g), AiStepResult::Done) {
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("{:?} w {:.1} s; {:?}", turn.take_notes(), started.elapsed().as_secs_f64(), cfg.memory.lock().unwrap());
    }

    /// The JSON schema the API receives can be built for the reply type.
    #[test]
    fn reply_schema_builds() {
        let _ = anthropic::types::beta::messages::BetaJsonOutputFormat::for_type::<Orders>();
    }
}
