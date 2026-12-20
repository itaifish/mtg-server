use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};

use mtg_engine::action::LoggedAction;
use mtg_engine::game::state::GameState;
use mtg_engine::replay::{replay, GameLog, ReplayError};
use serde::de::DeserializeOwned;
use serde_json::Value;
use thiserror::Error;

use super::diff::{first_difference, Difference};

pub const STARTING_STATE: &str = "starting_state";
pub const ACTION_LOG: &str = "action log";
pub const STATE: &str = "state";
const UNKNOWN_PANIC: &str = "no message";

/// One started game as the database holds it.
#[derive(Debug, Clone)]
pub struct GameRow {
    pub starting_state: Value,
    /// Every logged action in order, each as `LoggedAction` serializes.
    pub actions: Value,
    pub state: Value,
    /// How many actions the game row says were logged.
    pub logged_actions: i64,
    /// The build that made the save that started the game. `None` in a
    /// row that started before the column existed.
    pub started_by: Option<String>,
    /// The build that made the last save. `None` in a row last saved
    /// before the column existed.
    pub saved_by: Option<String>,
}

impl GameRow {
    /// Whether `build` started the game and made the last save of the row.
    /// Only such a row can be compared:
    ///
    /// - The replay runs the whole log through the engine of this build. An
    ///   action that an earlier engine played can end differently in this
    ///   one, or be refused.
    /// - A row that an earlier build saved last lacks every state field
    ///   added since, and the replay fills those fields.
    pub fn was_played_by(&self, build: &str) -> bool {
        self.started_by.as_deref() == Some(build) && self.saved_by.as_deref() == Some(build)
    }
}

/// Why a game does not replay to its stored state.
#[derive(Debug, Error)]
pub enum Failure {
    #[error("the {part} does not load: {reason}")]
    Unreadable { part: &'static str, reason: String },
    #[error("actions in the log: {found}, actions the game row counts: {logged}")]
    Incomplete { logged: i64, found: usize },
    #[error("{0}")]
    Refused(#[from] ReplayError),
    #[error("the replay and the stored state first differ at {0}")]
    Mismatch(Difference),
    #[error("a state does not serialize: {0}")]
    Unserializable(#[from] serde_json::Error),
    #[error("the engine panicked: {0}")]
    Panicked(String),
}

fn loaded<T: DeserializeOwned>(part: &'static str, value: &Value) -> Result<T, Failure> {
    T::deserialize(value).map_err(|error| Failure::Unreadable {
        part,
        reason: error.to_string(),
    })
}

/// A stored row can lack the `first_id` that the replay sets (CR 400.7). The
/// field does not change the game, so the check leaves it out.
fn without_first_ids(mut state: GameState) -> GameState {
    for card in state.objects.values_mut() {
        card.first_id = None;
    }
    state
}

/// Replays the log of the game and compares the result with the stored
/// state. Both states are compared as the server would store them now, so a
/// row saved in an earlier shape matches when it holds the same game.
pub fn check(row: &GameRow) -> Result<(), Failure> {
    let starting_state: GameState = loaded(STARTING_STATE, &row.starting_state)?;
    let actions: Vec<LoggedAction> = loaded(ACTION_LOG, &row.actions)?;
    let stored = without_first_ids(loaded(STATE, &row.state)?);
    if i64::try_from(actions.len()).ok() != Some(row.logged_actions) {
        return Err(Failure::Incomplete {
            logged: row.logged_actions,
            found: actions.len(),
        });
    }
    let replayed = replay(&GameLog {
        starting_state,
        actions,
    })?;
    let replayed = serde_json::to_value(without_first_ids(replayed))?;
    let stored = serde_json::to_value(&stored)?;
    first_difference(&replayed, &stored)
        .map_or(Ok(()), |difference| Err(Failure::Mismatch(difference)))
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| UNKNOWN_PANIC.to_string())
}

/// Runs `check` and reports a panic as a failure of that game, so that one
/// game the engine cannot handle does not end the run.
pub fn guarded(check: impl FnOnce() -> Result<(), Failure>) -> Result<(), Failure> {
    catch_unwind(AssertUnwindSafe(check))
        .unwrap_or_else(|payload| Err(Failure::Panicked(panic_message(payload.as_ref()))))
}
