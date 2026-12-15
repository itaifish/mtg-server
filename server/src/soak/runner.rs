use std::any::Any;
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::game::state::{GameState, GameStatus};

use super::bot::{Anomaly, Bot, BotAction};
use super::coverage::Coverage;
use super::failure::{Failure, FailureKind};
use super::invariants::{check, serialization_round_trip, step_mark, Baseline};
use super::matchup::{new_lobby, Lobby, Matchup};
use super::style::Style;

/// A game stops after this many turns.
pub(crate) const TURN_CAP: u32 = 60;
/// A game at the turn cap fails when nothing moved it toward its end in
/// this many turns. A game that still trades damage or draws cards is long,
/// not stuck: the soak found Ensnaring Bridge locks that end only when a
/// library runs out.
pub(crate) const STALLED_TURNS: u32 = 10;

/// Whether a game at the turn cap made no progress for `STALLED_TURNS`
/// turns. Exactly `STALLED_TURNS` is still moving.
pub(crate) fn stalled_at_turn_cap(turn: u32, last_progress: u32) -> bool {
    turn.saturating_sub(last_progress) > STALLED_TURNS
}
/// Steps in a row in which nobody could act or nothing changed.
pub(crate) const STALL_LIMIT: u32 = 50;
/// Far more steps than a 60-turn game takes, so a loop that keeps changing
/// the state still ends.
const MAX_STEPS: u32 = 100_000;
/// The JSON round trip runs on every step that leaves a decision pending,
/// whose continuation is the hardest part of the state to store, and on
/// every this many steps otherwise.
pub(crate) const ROUND_TRIP_EVERY: u32 = 25;
/// The actions kept for the report of a failing game.
const TRAIL_LENGTH: usize = 25;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Won {
        seat: String,
    },
    Draw,
    /// The game reached the turn cap while it still moved toward its end.
    Capped,
    /// A replay stopped at its step limit.
    Stopped,
    Failed(Failure),
}

#[derive(Debug, Clone)]
pub(crate) struct GameReport {
    pub(crate) matchup: Matchup,
    pub(crate) seed: u64,
    pub(crate) steps: u32,
    pub(crate) turns: u32,
    pub(crate) outcome: Outcome,
    pub(crate) anomalies: Vec<Anomaly>,
    pub(crate) coverage: Coverage,
    /// The last actions before the game ended, oldest first.
    pub(crate) trail: Vec<BotAction>,
}

impl GameReport {
    pub(crate) fn failure(&self) -> Option<&Failure> {
        match &self.outcome {
            Outcome::Failed(failure) => Some(failure),
            _ => None,
        }
    }
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(ToString::to_string))
        .unwrap_or_default()
}

/// What a player loses the game by: the life total (CR 104.3b), the cards
/// left to draw (CR 104.3c) and the poison counters (CR 104.3d).
pub(crate) type ProgressMark = (i32, usize, u32);

/// A change in any mark brings the game closer to its end.
pub(crate) fn progress_marks(state: &GameState) -> Vec<ProgressMark> {
    state
        .players
        .iter()
        .map(|player| {
            let library = state
                .player_zones
                .get(&player.id)
                .map_or(0, |zones| zones.library.len());
            (player.life_total, library, player.poison_counters)
        })
        .collect()
}

fn finished_outcome(state: &GameState) -> Outcome {
    let winners: Vec<&str> = state
        .players
        .iter()
        .filter(|player| !player.has_lost)
        .map(|player| player.id.as_str())
        .collect();
    match winners.as_slice() {
        [seat] => Outcome::Won {
            seat: seat.to_string(),
        },
        _ => Outcome::Draw,
    }
}

/// Plays one game from the lobby with the bot driving both seats. With
/// `step_limit`, the game stops after that many steps, so a regression test
/// replays the actions before a failure and then checks the failing step.
pub(crate) fn play(
    matchup: Matchup,
    seed: u64,
    style: Style,
    step_limit: Option<u32>,
) -> GameReport {
    let Lobby { mut state, lines } = new_lobby(matchup, seed, style);
    let baseline = Baseline::of(&state);
    let mut bot = Bot::new(seed, style);
    for line in lines {
        bot.coverage.count(line);
    }
    let mut trail: VecDeque<BotAction> = VecDeque::with_capacity(TRAIL_LENGTH);
    let mut stalled = 0;
    let mut steps = 0;
    let mut last_marks = progress_marks(&state);
    let mut last_progress = state.turn_number;
    let outcome = loop {
        if state.status == GameStatus::Finished {
            break match serialization_round_trip(&state) {
                Ok(()) => finished_outcome(&state),
                Err(failure) => Outcome::Failed(failure),
            };
        }
        let marks = progress_marks(&state);
        if marks != last_marks {
            last_marks = marks;
            last_progress = state.turn_number;
        }
        if state.turn_number > TURN_CAP {
            if !stalled_at_turn_cap(state.turn_number, last_progress) {
                break Outcome::Capped;
            }
            break Outcome::Failed(Failure::new(
                FailureKind::TurnCap,
                format!(
                    "no winner after {TURN_CAP} turns, and no life total, library or poison \
                     count changed since turn {last_progress}"
                ),
            ));
        }
        if steps >= MAX_STEPS {
            break Outcome::Failed(Failure::new(
                FailureKind::StepCap,
                format!("{MAX_STEPS} steps on turn {}", state.turn_number),
            ));
        }
        if step_limit.is_some_and(|limit| steps >= limit) {
            break Outcome::Stopped;
        }
        steps += 1;
        let before = step_mark(&state);
        let actions_before = state.action_count;
        let status_before = state.status;
        let result = catch_unwind(AssertUnwindSafe(|| bot.step(&mut state)));
        let progressed = match result {
            Err(payload) => {
                break Outcome::Failed(Failure::new(FailureKind::Panic, panic_message(&*payload)))
            }
            Ok(Err(failure)) => break Outcome::Failed(failure),
            Ok(Ok(None)) => false,
            Ok(Ok(Some(action))) => {
                if trail.len() == TRAIL_LENGTH {
                    trail.pop_front();
                }
                trail.push_back(action);
                state.action_count != actions_before
                    || state.status != status_before
                    || step_mark(&state) != before
            }
        };
        stalled = if progressed { 0 } else { stalled + 1 };
        if stalled >= STALL_LIMIT {
            break Outcome::Failed(Failure::new(
                FailureKind::SoftLock,
                format!(
                    "nobody acted for {STALL_LIMIT} steps: turn {} {:?}, priority {}, stack {}, \
                     pending {:?}",
                    state.turn_number,
                    state.phase,
                    state.priority_player().id,
                    state.stack.len(),
                    state
                        .pending_decision
                        .as_ref()
                        .map(|decision| &decision.kind)
                ),
            ));
        }
        let round_trip = state.pending_decision.is_some() || steps % ROUND_TRIP_EVERY == 0;
        if let Err(failure) = check(&state, &baseline, before, round_trip) {
            break Outcome::Failed(failure);
        }
    };
    GameReport {
        matchup,
        seed,
        steps,
        turns: state.turn_number,
        outcome,
        anomalies: bot.anomalies,
        coverage: bot.coverage,
        trail: trail.into(),
    }
}
