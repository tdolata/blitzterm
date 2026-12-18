//! Computer opponents. Three kinds share one interface ([`AiTurnRunner`]), so the battle screen
//! animates any of them the same way:
//! - [`AiKind::Basic`] ("prosty"): the original greedy AI, every unit on its own;
//! - [`AiKind::Tactical`] ("taktyczny", default): plans the whole turn — fire first, focus on
//!   weakened units, weigh danger before moving, hold objectives, pull back worn-out units;
//! - [`AiKind::Llm`] ("llm"): a language model reads the situation and gives orders, which the
//!   tactical AI carries out (so no illegal move is possible); without a connection it falls back
//!   to the tactical AI for that turn.
//!
//! Every AI plays either side, which lets two AIs play a battle against each other (the arena
//! used to measure them).

pub mod basic;
pub mod llm;
pub mod tactical;

use crate::game::{GameState, Side};
use crate::hex::Hex;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum AiStepResult {
    Action {
        actor_hex: Hex,
        target_hex: Option<Hex>,
        is_attack: bool,
        visible: bool,
        banner: String,
    },
    /// Nothing to show yet: the AI is still thinking (the language model has not answered).
    Waiting { banner: String },
    Done,
}

/// Which computer opponent plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiKind {
    Basic,
    #[default]
    Tactical,
    Llm,
}

impl AiKind {
    pub const ALL: [AiKind; 3] = [AiKind::Basic, AiKind::Tactical, AiKind::Llm];

    /// Name used on the command line and in `settings.toml`.
    pub fn id(self) -> &'static str {
        match self {
            AiKind::Basic => "prosty",
            AiKind::Tactical => "taktyczny",
            AiKind::Llm => "llm",
        }
    }

    pub fn from_id(s: &str) -> Option<AiKind> {
        match s {
            "prosty" | "basic" => Some(AiKind::Basic),
            "taktyczny" | "taktyczne" | "tactical" => Some(AiKind::Tactical),
            "llm" => Some(AiKind::Llm),
            _ => None,
        }
    }

    /// One sentence on what this opponent does (Main Menu status line).
    pub fn describe(self) -> &'static str {
        match self {
            AiKind::Basic => "Każdy oddział działa sam, zachłannie.",
            AiKind::Tactical => "Planuje całą turę: ostrzał przed szturmem, obsada celów, odwrót osłabionych.",
            AiKind::Llm => "Claude wydaje rozkazy, AI taktyczne je wykonuje; wymaga dostępu do API Claude.",
        }
    }

    /// Short label for the battle heading.
    pub fn label(self) -> &'static str {
        match self {
            AiKind::Basic => "prosty",
            AiKind::Tactical => "taktyczny",
            AiKind::Llm => "dowódca LLM",
        }
    }
}

pub fn opponent(side: Side) -> Side {
    match side {
        Side::Player => Side::Enemy,
        Side::Enemy => Side::Player,
    }
}

/// Reachable hexes in map order: the AI's choices must not depend on hash-map iteration order,
/// otherwise a loaded game (or the same game replayed) would go differently.
pub fn sorted_hexes<V>(reachable: &HashMap<Hex, V>) -> Vec<Hex> {
    let mut hexes: Vec<Hex> = reachable.keys().copied().collect();
    hexes.sort_by_key(|h| (h.row, h.col));
    hexes
}

enum Inner {
    Basic(basic::BasicTurn),
    Tactical(tactical::TacticalTurn),
    Llm(llm::LlmTurn),
}

/// One side's turn, played one action at a time so the UI can animate it.
pub struct AiTurnRunner {
    inner: Inner,
}

impl AiTurnRunner {
    pub fn new(game: &GameState, side: Side, kind: AiKind, llm_cfg: &llm::LlmConfig) -> Self {
        let inner = match kind {
            AiKind::Basic => Inner::Basic(basic::BasicTurn::new(game, side)),
            AiKind::Tactical => Inner::Tactical(tactical::TacticalTurn::new(game, side)),
            AiKind::Llm => Inner::Llm(llm::LlmTurn::start(game, side, llm_cfg)),
        };
        Self { inner }
    }

    pub fn step(&mut self, game: &mut GameState) -> AiStepResult {
        match &mut self.inner {
            Inner::Basic(t) => t.step(game),
            Inner::Tactical(t) => t.step(game),
            Inner::Llm(t) => t.step(game),
        }
    }

    /// Notes for the battle log once the turn is over (e.g. the language model's plan, or why it
    /// could not be asked), taken once.
    pub fn take_notes(&mut self) -> Vec<String> {
        match &mut self.inner {
            Inner::Llm(t) => t.take_notes(),
            _ => Vec::new(),
        }
    }
}

/// Plays `side`'s whole turn at once (tests, the arena, skipping the animation). Waits for a
/// language model if one is thinking.
pub fn run_side_turn(game: &mut GameState, side: Side, kind: AiKind, llm_cfg: &llm::LlmConfig) -> Vec<String> {
    let mut runner = AiTurnRunner::new(game, side, kind, llm_cfg);
    loop {
        match runner.step(game) {
            AiStepResult::Done => break,
            AiStepResult::Waiting { .. } => std::thread::sleep(std::time::Duration::from_millis(20)),
            AiStepResult::Action { .. } => {}
        }
    }
    runner.take_notes()
}

/// Plays the enemy's whole turn with the given AI and ends it (tests).
#[allow(dead_code)]
pub fn run_enemy_turn_with(game: &mut GameState, kind: AiKind) {
    run_side_turn(game, Side::Enemy, kind, &llm::LlmConfig::default());
    game.end_enemy_turn();
}

/// Plays the enemy's whole turn with the default AI and ends it (tests).
#[allow(dead_code)]
pub fn run_enemy_turn(game: &mut GameState) {
    run_enemy_turn_with(game, AiKind::default());
}

#[cfg(test)]
mod arena;
