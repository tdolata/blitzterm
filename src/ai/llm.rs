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
/// The commander's starting doctrine (one rule per line): lessons from earlier campaigns, kept
/// universal. After each battle of a campaign the commander rewrites its own copy.
const STARTING_DOCTRINE: &str = include_str!("doctrine.txt");

fn starting_doctrine() -> Vec<String> {
    STARTING_DOCTRINE.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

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
    /// The commander's doctrine: lessons it drew from earlier battles (kept for the whole
    /// campaign, unlike the memory of plans).
    doctrine: Arc<Mutex<Vec<String>>>,
    /// Standing orders from high command, put into every prompt (e.g. how to treat the army).
    pub guidance: Option<String>,
    /// The agent session kept open for this game (ACP); clones of the config share it.
    session: Arc<Mutex<Option<AcpSession>>>,
    /// Whether the session has had this battle's briefing (rules, map, unit types) already.
    briefed: Arc<std::sync::atomic::AtomicBool>,
    /// A cheaper model for the turns of a battle (the main model writes the debrief and runs the
    /// HQ). For an ACP agent it is passed as `ANTHROPIC_MODEL` to the agent's process.
    pub turn_model: Option<String>,
    /// The agent session for the debrief and HQ when turns use another model (ACP).
    staff_session: Arc<Mutex<Option<AcpSession>>>,
    /// Objective owners sent last turn (listed again only when they change).
    last_owners: Arc<Mutex<Option<Owners>>>,
    /// The last orders the model gave and the situation they were given in: while nothing
    /// important changes, they stay in force without a new request.
    last_orders: Arc<Mutex<Option<(Orders, Snapshot)>>>,
    /// Turns played on standing orders since the model was last asked (it is told about them).
    standing_turns: Arc<Mutex<Vec<u32>>>,
    /// Requests made and tokens used so far (shared by every clone of this config).
    pub usage: Arc<Mutex<LlmUsage>>,
}

/// Who holds each objective, in map order.
type Owners = Vec<(Hex, Option<Side>)>;

/// What decides whether standing orders still fit the situation.
#[derive(Debug, Clone, PartialEq)]
struct Snapshot {
    turn: u32,
    visible_foes: Vec<u32>,
    own_units: usize,
    own_strength: i32,
    owners: Owners,
    /// Victory objectives this side still has to take (none: the enemy has to be found and destroyed).
    to_take: usize,
}

/// Turns a model's orders may stay in force without asking again.
const STANDING_TURNS: u32 = 3;

impl Snapshot {
    fn of(game: &GameState, side: Side) -> Self {
        let fog = side == Side::Player && game.fow_enabled;
        let mut visible_foes: Vec<u32> = game
            .units
            .iter()
            .filter(|u| u.side == opponent(side) && u.strength > 0)
            .filter(|u| !fog || game.visible_hexes.contains(&u.pos))
            .map(|u| u.id)
            .collect();
        visible_foes.sort_unstable();
        let own: Vec<_> = game.units.iter().filter(|u| u.side == side && u.strength > 0).collect();
        let mut owners: Vec<(Hex, Option<Side>)> = game.objectives.values().map(|o| (o.pos, o.owner)).collect();
        owners.sort_by_key(|(h, _)| (h.row, h.col));
        let to_take = game.objectives.values().filter(|o| o.is_victory_hex && o.owner != Some(side)).count();
        Self {
            to_take,
            turn: game.turn,
            visible_foes,
            own_units: own.len(),
            own_strength: own.iter().map(|u| u.strength).sum(),
            owners,
        }
    }

    /// Whether orders given in `self` still fit `now`: no new or vanished enemy in sight, no unit
    /// lost, no heavy losses, no objective changing hands, and not too many turns ago.
    fn still_fits(&self, now: &Snapshot) -> bool {
        // With no enemy in sight and nothing to capture, the enemy has to be searched for: every
        // turn needs fresh orders.
        let searching = now.visible_foes.is_empty() && now.to_take == 0;
        !searching
            && now.turn > self.turn
            && now.turn - self.turn < STANDING_TURNS
            && now.visible_foes == self.visible_foes
            && now.own_units >= self.own_units
            && now.own_strength + 3 > self.own_strength
            && now.owners == self.owners
    }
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
            doctrine: Arc::default(),
            guidance: None,
            session: Arc::default(),
            briefed: Arc::default(),
            turn_model: None,
            staff_session: Arc::default(),
            last_owners: Arc::default(),
            last_orders: Arc::default(),
            standing_turns: Arc::default(),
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
        Self {
            memory: Arc::default(),
            doctrine: Arc::default(),
            session: Arc::default(),
            briefed: Arc::default(),
            staff_session: Arc::default(),
            last_owners: Arc::default(),
            last_orders: Arc::default(),
            standing_turns: Arc::default(),
            ..self.clone()
        }
    }

    /// Replaces the commander's doctrine (lessons from earlier battles).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn set_doctrine(&self, lessons: Vec<String>) {
        if let Ok(mut d) = self.doctrine.lock() {
            *d = lessons;
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn doctrine(&self) -> Vec<String> {
        self.doctrine.lock().map(|d| d.clone()).unwrap_or_default()
    }

    /// The plans of the current battle so far (most recent last).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn plans(&self) -> Vec<String> {
        self.memory.lock().map(|m| m.clone()).unwrap_or_default()
    }

    /// Forgets earlier plans (a new battle).
    pub fn forget(&self) {
        if let Ok(mut m) = self.memory.lock() {
            m.clear();
        }
        // A new battle: a new agent session (the conversation does not grow across battles; the
        // doctrine carries the lessons) and the full briefing again.
        self.briefed.store(false, std::sync::atomic::Ordering::Relaxed);
        for slot in [&self.session, &self.staff_session] {
            if let Ok(mut s) = slot.lock() {
                *s = None;
            }
        }
        if let Ok(mut l) = self.last_owners.lock() {
            *l = None;
        }
        if let Ok(mut l) = self.last_orders.lock() {
            *l = None;
        }
        if let Ok(mut n) = self.standing_turns.lock() {
            n.clear();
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
    /// For `upgrade`: id of the unit type to upgrade to.
    #[serde(default)]
    pub target_type: Option<String>,
    /// For `reinforce`: elite replacements (keep the experience, cost half again as much).
    #[serde(default)]
    pub elite: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Attack,
    Move,
    Hold,
    Retreat,
    Resupply,
    /// Upgrade to `target_type` (next to an own mobilisation point; uses the unit's turn).
    Upgrade,
    /// Replacements, regular or elite (uses the unit's turn).
    Reinforce,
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
        // Nothing important has changed since the last orders: they stay in force, no request.
        let now = Snapshot::of(game, side);
        let standing = cfg
            .last_orders
            .lock()
            .ok()
            .and_then(|l| l.as_ref().filter(|(_, then)| then.still_fits(&now)).map(|(o, then)| (o.clone(), then.turn)));
        if let Some((orders, given)) = standing {
            if let Ok(mut n) = cfg.standing_turns.lock() {
                n.push(game.turn);
            }
            // Movement and attack orders only: purchases, upgrades and replacements are not repeated.
            let kept = Orders {
                plan: orders.plan.clone(),
                recruit: None,
                orders: orders
                    .orders
                    .into_iter()
                    .filter(|o| matches!(o.action, Action::Attack | Action::Move | Action::Hold | Action::Retreat | Action::Auto))
                    .collect(),
            };
            let (intents, _) = intents_from(game, side, &kept);
            return Self {
                side,
                state: State::Acting(Box::new(TacticalTurn::with_orders(side, intents, None))),
                cfg: cfg.clone(),
                notes: vec![format!("Rozkazy z tury {} pozostają w mocy (sytuacja bez zmian).", given)],
            };
        }
        let (system, situation) = prompt(game, side, cfg);
        let (tx, rx) = mpsc::channel();
        let model = cfg.turn_model.clone().unwrap_or_else(|| cfg.model.clone());
        let effort = cfg.effort.clone();
        let usage = cfg.usage.clone();
        let transport = cfg.transport.clone();
        let (session, briefed) = (cfg.session.clone(), cfg.briefed.clone());
        let turn_model = cfg.turn_model.clone();
        std::thread::spawn(move || {
            let answer = match &transport {
                Transport::Api => ask(&model, &effort, system, situation, &usage),
                Transport::Acp(command) => {
                    let command = match &turn_model {
                        Some(m) => format!("env ANTHROPIC_MODEL={m} {command}"),
                        None => command.clone(),
                    };
                    ask_acp(&session, &briefed, &command, system, situation, &usage)
                }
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
                    // Upgrades and replacements first: they use the unit's turn.
                    for o in &orders.orders {
                        let own = game.unit_by_id(o.unit_id).is_some_and(|u| u.side == self.side && u.strength > 0);
                        if !own {
                            continue;
                        }
                        let name = game.unit_by_id(o.unit_id).map(|u| u.name.clone()).unwrap_or_default();
                        match o.action {
                            Action::Upgrade => {
                                let to = o.target_type.clone().unwrap_or_default();
                                match game.upgrade_unit(o.unit_id, &to) {
                                    Ok(()) => self.notes.push(format!("Ulepszono {} → {}.", name, to)),
                                    Err(e) => self.notes.push(format!("Ulepszenie {} odrzucone: {}", name, e)),
                                }
                            }
                            Action::Reinforce => {
                                let elite = o.elite.unwrap_or(false);
                                match game.reinforce_unit(o.unit_id, elite) {
                                    Ok(()) => self.notes.push(format!(
                                        "Uzupełnienia {} dla {}.",
                                        if elite { "elitarne" } else { "zwykłe" },
                                        name
                                    )),
                                    Err(e) => self.notes.push(format!("Uzupełnienie {} odrzucone: {}", name, e)),
                                }
                            }
                            _ => {}
                        }
                    }
                    let (intents, recruit) = intents_from(game, self.side, &orders);
                    self.notes.push(format!(
                        "Dowódca przeciwnika ({}) wydał {} rozkazów.",
                        self.cfg.transport.label(),
                        intents.len()
                    ));
                    if let Ok(mut l) = self.cfg.last_orders.lock() {
                        *l = Some((orders.clone(), Snapshot::of(game, self.side)));
                    }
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
            // Carried out before the turn; the unit then stays where it is.
            Action::Upgrade | Action::Reinforce => Intent::Hold,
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
fn ask_acp(
    session: &Mutex<Option<AcpSession>>,
    briefed: &std::sync::atomic::AtomicBool,
    command: &str,
    system: String,
    situation: String,
    usage: &Mutex<LlmUsage>,
) -> Result<Orders, String> {
    use std::sync::atomic::Ordering;
    // The briefing (rules, map, unit types, doctrine) goes once per battle; later turns carry
    // only the situation, the session remembers the rest.
    let first = !briefed.load(Ordering::Relaxed);
    let prompt = if first {
        acp_prompt(&system, &situation)
    } else {
        format!("{situation}\n\nOdpowiedz jak poprzednio: WYŁĄCZNIE jednym obiektem JSON z rozkazami, bez narzędzi.")
    };
    let reply = ask_acp_text(session, command, prompt, usage)?;
    if first {
        briefed.store(true, Ordering::Relaxed);
    }
    parse_orders(&reply)
}

/// An agent session kept open across requests: a worker thread owns the connection and the
/// session and answers prompts one at a time, in order.
pub struct AcpSession {
    tx: tokio::sync::mpsc::UnboundedSender<(String, mpsc::Sender<Result<String, String>>)>,
}

impl std::fmt::Debug for AcpSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AcpSession")
    }
}

impl AcpSession {
    /// Starts the agent with `command` in an empty temporary directory and opens one session.
    fn open(command: &str) -> Result<Self, String> {
        use agent_client_protocol::schema::ProtocolVersion;
        use agent_client_protocol::v1::schema::InitializeRequest;
        use agent_client_protocol::v1::{ConnectionTo, SessionSetup};
        use agent_client_protocol::{AcpAgent, Agent, Client};
        use std::str::FromStr;

        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let workdir = std::env::temp_dir().join(format!("blitzterm-acp-{}-{}", std::process::id(), n));
        std::fs::create_dir_all(&workdir).map_err(|e| format!("nie można utworzyć katalogu agenta: {e}"))?;
        let agent = AcpAgent::from_str(command).map_err(|e| format!("niepoprawne polecenie agenta ACP „{command}”: {e}"))?;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(String, mpsc::Sender<Result<String, String>>)>();
        let label = command.to_string();
        std::thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
                return;
            };
            let dir = workdir.clone();
            let ended = runtime.block_on(async move {
                Client
                    .v1()
                    .connect_with(agent, async |cx: ConnectionTo<Agent>| {
                        cx.send_request(InitializeRequest::new(ProtocolVersion::V1)).block_task().await?;
                        cx.build_session(&dir)
                            .block_task()
                            .run_until(async |SessionSetup { mut session, .. }| {
                                while let Some((prompt, reply)) = rx.recv().await {
                                    session.send_prompt(prompt)?;
                                    // Answers permission requests with an error, i.e. refuses them.
                                    let text = session.read_to_string().await.map_err(|e| e.to_string());
                                    let _ = reply.send(text);
                                }
                                Ok(())
                            })
                            .await
                    })
                    .await
            });
            // The session ended (the agent quit or failed); waiting requests see their channel
            // close, and the next request opens a new session.
            let _ = (ended, label);
            let _ = std::fs::remove_dir_all(&workdir);
        });
        Ok(Self { tx })
    }
}

/// Sends one prompt in the game's open agent session (opening it first if needed) and returns the
/// whole text reply. A session that has died is reopened once.
fn ask_acp_text(session: &Mutex<Option<AcpSession>>, command: &str, prompt: String, usage: &Mutex<LlmUsage>) -> Result<String, String> {
    let send = |prompt: String| -> Result<mpsc::Receiver<Result<String, String>>, String> {
        let mut slot = session.lock().map_err(|_| "sesja agenta niedostępna".to_string())?;
        if slot.is_none() {
            *slot = Some(AcpSession::open(command)?);
        }
        let (tx, rx) = mpsc::channel();
        match slot.as_ref().map(|s| s.tx.send((prompt, tx))) {
            Some(Ok(())) => Ok(rx),
            _ => {
                *slot = None;
                Err("sesja agenta zamknięta".to_string())
            }
        }
    };
    let rx = match send(prompt.clone()) {
        Ok(rx) => rx,
        Err(_) => send(prompt)?,
    };
    let reply = rx.recv().map_err(|_| "sesja agenta przerwana".to_string())??;
    if let Ok(mut u) = usage.lock() {
        u.calls += 1;
    }
    Ok(reply)
}

/// The prompt for an ACP agent: the same briefing as for the API, plus the reply format spelled
/// out (an agent has no structured-output switch).
fn acp_prompt(system: &str, situation: &str) -> String {
    format!(
        "{system}\n\n{situation}\n\n\
         WAŻNE: nie używaj żadnych narzędzi, nie czytaj ani nie zapisuj plików, nie uruchamiaj poleceń. \
         Odpowiedz WYŁĄCZNIE jednym obiektem JSON, bez komentarzy i bez bloku kodu, w tym formacie:\n\
         {{\"plan\": \"plan na tę turę w jednym zdaniu\", \"orders\": [\
         {{\"unit_id\": 12, \"action\": \"attack\", \"target_unit_id\": 31}}, \
         {{\"unit_id\": 14, \"action\": \"move\", \"target_col\": 9, \"target_row\": 4}}, \
         {{\"unit_id\": 15, \"action\": \"reinforce\", \"elite\": true}}, \
         {{\"unit_id\": 16, \"action\": \"upgrade\", \"target_type\": \"id_typu\"}}]}}\n\
         \"action\" to jedno z: attack, move, hold, retreat, resupply, upgrade, reinforce, auto. \"recruit\" to id typu oddziału albo null."
    )
}

/// Reads the orders from an agent's text reply: the first JSON object in it (a code fence or a
/// sentence around it is tolerated).
fn parse_orders(reply: &str) -> Result<Orders, String> {
    let start = reply.find('{').ok_or_else(|| format!("odpowiedź bez rozkazów: {}", excerpt(reply)))?;
    let end = reply.rfind('}').filter(|&e| e > start).ok_or_else(|| format!("niepełna odpowiedź: {}", excerpt(reply)))?;
    lenient_json::<Orders>(&reply[start..=end]).map_err(|e| format!("rozkazy w złym formacie ({e}): {}", excerpt(reply)))
}

/// Reads JSON of type `T` forgivingly: a field repeated in one object (a slip models make) keeps
/// its last value instead of rejecting the whole answer.
fn lenient_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    match serde_json::from_str::<T>(text) {
        Ok(v) => Ok(v),
        Err(first) => serde_json::from_str::<serde_json::Value>(text)
            .map_err(|_| first.to_string())
            .and_then(|v| serde_json::from_value::<T>(v).map_err(|e| e.to_string())),
    }
}

fn excerpt(s: &str) -> String {
    let t: String = s.trim().chars().take(120).collect();
    if s.trim().chars().count() > 120 {
        format!("{t}…")
    } else {
        t
    }
}

/// The commander's decisions in the Campaign HQ between battles.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
pub struct HqPlan {
    /// The reasoning in two or three sentences.
    pub plan: String,
    /// Units to bring back to full strength (by their number on the roster).
    #[serde(default)]
    pub reinforce: Vec<HqReinforce>,
    /// Units to upgrade (by their number on the roster) and the type to upgrade to.
    #[serde(default)]
    pub upgrade: Vec<HqUpgrade>,
    /// Veterans (at least one star, at full strength) to raise one step above strength 10.
    #[serde(default)]
    pub overstrength: Vec<usize>,
    /// Unit type ids to recruit into the core.
    #[serde(default)]
    pub recruit: Vec<String>,
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
pub struct HqReinforce {
    pub unit: usize,
    pub elite: bool,
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
pub struct HqUpgrade {
    pub unit: usize,
    pub to: String,
}

/// Asks the commander how to spend prestige in the Campaign HQ. `briefing` lists the core, the
/// prices and the next battle; the caller applies the plan by the game's rules.
#[cfg_attr(not(test), allow(dead_code))]
pub fn hq_plan(cfg: &LlmConfig, briefing: &str) -> Result<HqPlan, String> {
    let system = "Jesteś dowódcą kampanii w turowej grze operacyjnej. Jesteś w Sztabie między bitwami i rozdzielasz \
         prestiż. Zasady Sztabu: uzupełnienia zwykłe rozcieńczają doświadczenie, elitarne (o połowę droższe) je \
         zachowują; ulepszenie zachowuje gwiazdki i kosztuje różnicę cen + 40; przepełnienie (+1 siły ponad 10) tylko \
         dla weteranów z co najmniej jedną gwiazdką; rdzeń przechodzi do następnych bitew."
        .to_string();
    let mut situation = doctrine_text(cfg);
    situation.push_str(briefing);
    situation.push_str(
        "\n\nZdecyduj: uzupełnienia (zwykłe lub elitarne), ulepszenia, przepełnienie weteranów i werbunek nowych \
         oddziałów do rdzenia. Wydatki są realizowane w podanej kolejności (uzupełnienia, ulepszenia, przepełnienie, \
         werbunek), dopóki starcza prestiżu; pozycje niezgodne z zasadami zostaną pominięte. Prestiż, którego nie \
         wydasz, przechodzi do bitwy (werbunek i uzupełnienia w jej trakcie).",
    );
    let example = "{\"plan\": \"…\", \"reinforce\": [{\"unit\": 2, \"elite\": true}], \
                   \"upgrade\": [{\"unit\": 4, \"to\": \"id_typu\"}], \"overstrength\": [1], \"recruit\": [\"id_typu\"]}";
    ask_structured::<HqPlan>(cfg, system, situation, example)
}

/// One request for a JSON answer of type `T`, by API (structured output) or ACP (JSON in text,
/// `example` shows the format).
#[cfg_attr(not(test), allow(dead_code))]
fn ask_structured<T: serde::de::DeserializeOwned + schemars::JsonSchema>(
    cfg: &LlmConfig,
    system: String,
    situation: String,
    example: &str,
) -> Result<T, String> {
    match &cfg.transport {
        Transport::Api => {
            use anthropic::types::beta::messages::{
                BetaEffortLevel, BetaJsonOutputFormat, BetaMessageParam, BetaOutputConfig, BetaTextBlockParam,
                MessageCreateParams,
            };
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
            let (model, effort, usage) = (cfg.model.clone(), cfg.effort.clone(), cfg.usage.clone());
            runtime.block_on(async move {
                let client = anthropic::Client::from_env().map_err(|e| format!("brak danych logowania do API Claude: {e}"))?;
                let effort = match effort.as_str() {
                    "low" => BetaEffortLevel::Low,
                    "high" => BetaEffortLevel::High,
                    _ => BetaEffortLevel::Medium,
                };
                let params = MessageCreateParams::new(&model, [BetaMessageParam::user(situation)], 16000)
                    .system([BetaTextBlockParam::new(system)])
                    .output_config(BetaOutputConfig::new().format(BetaJsonOutputFormat::for_type::<T>()).effort(effort));
                let message = client.beta().messages().create(params).await.map_err(|e| e.to_string())?;
                if let Ok(mut u) = usage.lock() {
                    u.calls += 1;
                    u.input_tokens += message.usage.input_tokens;
                    u.output_tokens += message.usage.output_tokens;
                }
                message.parse_output::<T>().map_err(|e| e.to_string())
            })
        }
        Transport::Acp(command) => {
            // With a cheaper model for the turns, the debrief and the HQ go to a session of the main
            // model; a session that has seen a battle briefing already knows the rules.
            let slot = if cfg.turn_model.is_some() { &cfg.staff_session } else { &cfg.session };
            let knows_rules = slot.lock().map(|s| s.is_some()).unwrap_or(false);
            let head = if knows_rules { String::new() } else { format!("{system}\n\n") };
            let prompt = format!(
                "{head}{situation}\n\nWAŻNE: nie używaj żadnych narzędzi. Odpowiedz WYŁĄCZNIE jednym obiektem JSON w tym formacie:\n{example}"
            );
            let reply = ask_acp_text(slot, command, prompt, &cfg.usage)?;
            let start = reply.find('{').ok_or_else(|| format!("odpowiedź bez JSON: {}", excerpt(&reply)))?;
            let end = reply.rfind('}').filter(|&e| e > start).ok_or_else(|| format!("niepełna odpowiedź: {}", excerpt(&reply)))?;
            lenient_json::<T>(&reply[start..=end]).map_err(|e| format!("odpowiedź w złym formacie ({e}): {}", excerpt(&reply)))
        }
    }
}

/// Standing orders, the starting doctrine (always in force) and the commander's own lessons, as
/// one block of the briefing.
fn doctrine_text(cfg: &LlmConfig) -> String {
    let mut out = String::new();
    if let Some(g) = &cfg.guidance {
        out.push_str(&format!("Rozkaz stały naczelnego dowództwa:\n{}\n\n", g));
    }
    out.push_str("Doktryna podstawowa (zawsze obowiązuje):\n");
    for l in starting_doctrine() {
        out.push_str(&format!("- {}\n", l));
    }
    let own = cfg.doctrine();
    if !own.is_empty() {
        out.push_str("Twoje własne wnioski z tej kampanii (uzupełniają doktrynę podstawową):\n");
        for l in &own {
            out.push_str(&format!("- {}\n", l));
        }
    }
    out.push('\n');
    out
}

/// The commander's lessons after a battle.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
pub struct Lessons {
    /// The whole updated doctrine: at most 12 short, concrete rules.
    pub lessons: Vec<String>,
}

/// After a battle: shows the commander how it went and asks for its updated doctrine (lessons to
/// apply in the next battles). `report` describes the battle from the commander's side only.
#[cfg_attr(not(test), allow(dead_code))]
pub fn debrief(cfg: &LlmConfig, report: &str) -> Result<Vec<String>, String> {
    let current = cfg.doctrine();
    let system = "Jesteś dowódcą w turowej grze operacyjnej na mapie heksagonalnej, po zakończonej bitwie kampanii.".to_string();
    let mut situation = String::from("Meldunek z bitwy (tylko to, co widziałeś):\n");
    situation.push_str(report);
    situation.push_str("\n\nDoktryna podstawowa (obowiązuje zawsze, nie przepisuj jej):\n");
    for l in starting_doctrine() {
        situation.push_str(&format!("- {}\n", l));
    }
    situation.push_str("\nTwoje dotychczasowe wnioski:\n");
    if current.is_empty() {
        situation.push_str("(brak)\n");
    }
    for l in &current {
        situation.push_str(&format!("- {}\n", l));
    }
    situation.push_str(
        "\nNapisz zaktualizowane własne wnioski na kolejne bitwy: najwyżej 10 reguł, każda w jednym zdaniu \
         (do 200 znaków), ogólnych — bez numerów oddziałów, współrzędnych i nazw miejsc. Tylko to, czego doktryna \
         podstawowa nie mówi albo co ją doprecyzowuje; zachowaj sprawdzone, popraw lub usuń te, które zawiodły.",
    );
    let lessons: Lessons = ask_structured(cfg, system, situation, "{\"lessons\": [\"reguła 1\", \"reguła 2\"]}")?;
    let mut l = lessons.lessons;
    l.truncate(10);
    cfg.set_doctrine(l.clone());
    Ok(l)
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
    sys.push_str("Odległość mierzysz w heksach; współrzędne to (kolumna, wiersz); kolumny nieparzyste są przesunięte o pół heksu w dół.\n\n");
    sys.push_str("Zasady z Podręcznika Dowódcy (rozkazy wydajesz w JSON, wykonuje je oficer taktyczny):\n");
    sys.push_str(&crate::ui::rules_plain());
    sys.push('\n');
    sys.push_str(&doctrine_text(cfg));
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
    // Only the types that can appear in this battle: available in its year, plus any on the map.
    let year = game.scenario.year();
    let on_map: std::collections::HashSet<&str> = game.units.iter().map(|u| u.type_id.as_str()).collect();
    let mut types: Vec<&crate::data::UnitType> = game
        .campaign
        .unit_list
        .iter()
        .filter(|t| on_map.contains(t.id.as_str()) || (t.is_available_in_year(year) && !t.is_transport()))
        .collect();
    types.sort_by(|a, b| a.id.cmp(&b.id));
    for t in types {
        sys.push_str(&format!(
            "- {}: {}, {}, {}/{}, {}/{}, ruch {}, zasięg {}, koszt {}{}{}\n",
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
            if t.is_hard_target { ", cel ciężki" } else { "" },
            if t.upgrades_to.is_empty() { String::new() } else { format!(", ulepsza się do: {}", t.upgrades_to.join(", ")) }
        ));
    }
    sys.push_str(
        "\nOdpowiadasz rozkazami w JSON: krótki plan, opcjonalny werbunek (id typu, na który cię stać) i rozkazy \
         dla oddziałów: attack (target_unit_id), move (target_col, target_row), hold, retreat, resupply, \
         upgrade (target_type: id typu z listy ulepszeń oddziału; tylko obok własnego punktu mobilizacji, zużywa turę oddziału, \
         zachowuje doświadczenie), reinforce (elite: true = uzupełnienia elitarne, droższe o połowę, zachowują doświadczenie; \
         false = zwykłe, rozcieńczają doświadczenie; zużywa turę oddziału), auto. \
         Rozkazy wykonuje oficer taktyczny: dobiera drogę i pole ataku, więc wskazuj cele i kierunki, nie trasy. \
         Zapis oddziału w sytuacji: #id typ (kolumna,wiersz) sSIŁA aAMUNICJA oOKOPANIE, T = w transporcie, ★N = gwiazdki, \
         R = rdzeń (przechodzi do następnych bitew); →id,id = wrogowie w zasięgu ataku teraz; ~id@d = najbliższy widoczny wróg \
         w odległości d; uzZWYKŁE/ELITARNE = koszt uzupełnień; ul typ:koszt = ulepszenia możliwe teraz (oddział stoi przy \
         punkcie mobilizacji). \
         Oddziały bez rozkazu działają same. Odpowiadaj zwięźle: plan w jednym zdaniu, rozkazy tylko dla oddziałów, \
         które mają zrobić coś innego niż same by zrobiły, pomijaj pola null.\n",
    );

    // Current situation.
    let mut s = String::new();
    s.push_str(&format!(
        "Tura {} z {} ({} do tury {}). Pogoda: {}.\n",
        game.turn,
        game.max_turns,
        if side == Side::Player { "twoje wielkie zwycięstwo możliwe" } else { "wielkie zwycięstwo przeciwnika możliwe" },
        game.major_victory_turns,
        game.weather.label_for(theme)
    ));
    let prestige = if side == Side::Player { game.player_prestige } else { game.enemy_prestige };
    s.push_str(&format!("Twój prestiż: {}.\n", prestige));
    // Turns played on its previous orders without asking (to save requests) are named, so the
    // commander does not take them for its own repeated decisions.
    if let Ok(mut n) = cfg.standing_turns.lock() {
        if !n.is_empty() {
            let list: Vec<String> = n.iter().map(|t| t.to_string()).collect();
            s.push_str(&format!(
                "W turach {} obowiązywały twoje poprzednie rozkazy bez nowego zapytania (sytuacja się nie zmieniała).\n",
                list.join(", ")
            ));
            n.clear();
        }
    }
    s.push('\n');
    // Objectives: listed in full on the first turn of a battle and whenever an owner changes.
    let mut objs: Vec<_> = game.objectives.values().collect();
    objs.sort_by_key(|o| (o.pos.row, o.pos.col));
    let owners: Vec<(Hex, Option<Side>)> = objs.iter().map(|o| (o.pos, o.owner)).collect();
    // Only a kept-open session remembers the previous turn's list.
    let remembers = matches!(cfg.transport, Transport::Acp(_));
    let same_objectives = remembers && cfg.last_owners.lock().map(|l| l.as_ref() == Some(&owners)).unwrap_or(false);
    if let Ok(mut l) = cfg.last_owners.lock() {
        *l = Some(owners);
    }
    if same_objectives {
        s.push_str("Cele: bez zmian od poprzedniej tury.\n");
    } else {
        s.push_str("Cele (Z = zwycięstwa, M = mobilizacji):\n");
        for o in objs {
            let owner = match o.owner {
                Some(x) if x == side => "twój",
                Some(_) => "wroga",
                None => "neutralny",
            };
            let kind = match (o.is_victory_hex, o.is_deploy_hex) {
                (true, true) => "Z M",
                (true, false) => "Z",
                (false, true) => "M",
                _ => "-",
            };
            s.push_str(&format!("- {} ({},{}) {} {}\n", o.name, o.pos.col, o.pos.row, kind, owner));
        }
    }
    // One short line per unit (the format is explained in the briefing).
    let unit_line = |u: &crate::game::Unit| {
        let mut l = format!("#{} {} ({},{}) s{} a{}", u.id, u.type_id, u.pos.col, u.pos.row, u.strength, u.ammo);
        if u.entrenchment > 0 {
            l.push_str(&format!(" o{}", u.entrenchment));
        }
        if u.embarked {
            l.push_str(" T");
        }
        if u.side == side {
            if u.stars() > 0 {
                l.push_str(&format!(" ★{}", u.stars()));
            }
            if u.is_core {
                l.push_str(" R");
            }
        }
        l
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
        let mut l = unit_line(u);
        let in_range: Vec<String> = game.attackable_targets(u.id).iter().map(|id| id.to_string()).collect();
        if !in_range.is_empty() {
            l.push_str(&format!(" →{}", in_range.join(",")));
        } else if let Some(f) = foes.iter().min_by_key(|f| (u.pos.distance(f.pos), f.id)) {
            l.push_str(&format!(" ~{}@{}", f.id, u.pos.distance(f.pos)));
        }
        if let (Some(reg), Some(eli)) = (game.reinforce_cost(u.id, false), game.reinforce_cost(u.id, true)) {
            l.push_str(&format!(" uz{}/{}", reg, eli));
        }
        if side == Side::Player {
            let at_base = game.objectives.values().any(|o| {
                o.owner == Some(Side::Player) && (o.is_deploy_hex || o.pos == u.pos) && o.pos.distance(u.pos) <= 1
            });
            if at_base {
                let ups: Vec<String> = game
                    .upgrade_options(u.id)
                    .into_iter()
                    .filter(|(t, _)| !game.unit_type(t).is_transport())
                    .map(|(t, c)| format!("{}:{}", t, c))
                    .collect();
                if !ups.is_empty() {
                    l.push_str(&format!(" ul {}", ups.join(",")));
                }
            }
        }
        s.push_str(&format!("- {}\n", l));
    }
    s.push_str(if fog { "\nWróg widoczny teraz (reszta we mgle wojny):\n" } else { "\nWróg:\n" });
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
        if !m.is_empty() && !remembers {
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
            assert!(situation.contains(&format!("#{} ", u.id)), "unit {} missing", u.id);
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
            assert!(!situation.contains(&format!("#{} ", id)), "hidden enemy {} leaked", id);
        }
        let (_, enemy_view) = prompt(&g, Side::Enemy, &LlmConfig::default());
        assert!(g.units.iter().filter(|u| u.strength > 0).all(|u| enemy_view.contains(&format!("#{} ", u.id))));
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
                Order { unit_id: enemy, action: Action::Attack, target_unit_id: Some(player), target_col: None, target_row: None, target_type: None, elite: None },
                Order { unit_id: player, action: Action::Hold, target_unit_id: None, target_col: None, target_row: None, target_type: None, elite: None },
            ],
        };
        let (intents, recruit) = intents_from(&g, Side::Enemy, &orders);
        assert_eq!(intents.get(&enemy), Some(&Intent::Attack(player)));
        assert!(!intents.contains_key(&player), "orders for the other side are ignored");
        assert_eq!(recruit, None, "unknown unit types are not recruited");
        let bad = Orders {
            plan: String::new(),
            recruit: None,
            orders: vec![Order { unit_id: enemy, action: Action::Move, target_unit_id: None, target_col: Some(999), target_row: Some(999), target_type: None, elite: None }],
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
    /// A field repeated by mistake does not throw the orders away.
    #[test]
    fn repeated_field_is_tolerated() {
        let o = parse_orders(r#"{"plan":"p","recruit":null,"orders":[{"unit_id":1,"action":"move","target_unit_id":null,"target_col":3,"target_row":4,"target_col":5}]}"#)
            .expect("parsed");
        assert_eq!(o.orders[0].target_col, Some(5));
    }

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
    /// Orders stay in force without a request while the situation is unchanged, and lapse when
    /// it changes (a unit lost) or after a few turns.
    #[test]
    fn standing_orders_skip_requests() {
        let mut g = battle();
        let cfg = LlmConfig::default();
        let then = Snapshot::of(&g, Side::Enemy);
        let orders = Orders { plan: "plan".into(), recruit: None, orders: Vec::new() };
        *cfg.last_orders.lock().unwrap() = Some((orders, then.clone()));
        g.turn += 1;
        let turn = LlmTurn::start(&g, Side::Enemy, &cfg);
        assert!(matches!(turn.state, State::Acting(_)), "unchanged: no request");
        assert!(turn.notes[0].contains("pozostają w mocy"));
        let mut changed = Snapshot::of(&g, Side::Enemy);
        changed.own_units -= 1;
        assert!(!then.still_fits(&changed), "a lost unit calls for new orders");
        let mut later = Snapshot::of(&g, Side::Enemy);
        later.turn = then.turn + STANDING_TURNS;
        assert!(!then.still_fits(&later), "orders lapse after a few turns");
        cfg.forget();
        assert!(cfg.last_orders.lock().unwrap().is_none(), "a new battle starts afresh");
    }

    /// Sizes of the briefing and of one turn's situation (characters) for a large battle.
    #[test]
    #[ignore]
    fn prompt_sizes() {
        let camps = crate::data::load_all_campaigns(std::path::Path::new("campaigns")).unwrap();
        let camp = camps.into_iter().find(|c| c.meta.id == "ww1_west").unwrap();
        let mut g = GameState::new(camp, 3, None);
        g.fow_enabled = true;
        g.recompute_visibility();
        let (sys, sit) = prompt(&g, Side::Player, &LlmConfig::default());
        println!("odprawa {} znaków, sytuacja {} znaków", sys.chars().count(), sit.chars().count());
        let marks = ["Zasady z Podręcznika", "Rozkaz stały", "Twoja doktryna", "Doktryna podstawowa", "Mapa (", "Typy oddziałów", "\nOdpowiadasz"];
        let mut cuts: Vec<(usize, &str)> = marks.iter().filter_map(|m| sys.find(m).map(|i| (i, *m))).collect();
        cuts.push((0, "nagłówek"));
        cuts.sort();
        for (k, (i, m)) in cuts.iter().enumerate() {
            let end = cuts.get(k + 1).map(|c| c.0).unwrap_or(sys.len());
            println!("  {:<20} {} znaków", m, sys[*i..end].chars().count());
        }
    }

    /// Two prompts in one kept-open session (the agent remembers the first):
    /// `BLITZ_ACP="claude-agent-acp" cargo test acp_session_persists -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn acp_session_persists() {
        let Ok(command) = std::env::var("BLITZ_ACP") else {
            println!("Podaj polecenie agenta w BLITZ_ACP.");
            return;
        };
        let slot: Mutex<Option<AcpSession>> = Mutex::new(None);
        let usage = Mutex::new(LlmUsage::default());
        let started = Instant::now();
        let a = ask_acp_text(&slot, &command, "Zapamiętaj liczbę 4711. Odpowiedz tylko: OK".into(), &usage).unwrap();
        let t1 = started.elapsed().as_secs_f64();
        let b = ask_acp_text(&slot, &command, "Jaką liczbę kazałem ci zapamiętać? Odpowiedz samą liczbą.".into(), &usage).unwrap();
        println!("{a:?} ({t1:.1} s), {b:?} ({:.1} s)", started.elapsed().as_secs_f64() - t1);
        assert!(b.contains("4711"), "the session remembers");
        let m = ask_acp_text(&slot, &command, "Podaj swój dokładny identyfikator modelu, nic więcej.".into(), &usage).unwrap();
        println!("model: {m}");
    }

    #[test]
    fn reply_schema_builds() {
        let _ = anthropic::types::beta::messages::BetaJsonOutputFormat::for_type::<Orders>();
    }
}
