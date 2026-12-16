use thiserror::Error;

use crate::engine::actions::ActionError;
use crate::game::state::{GameState, GameStatus};

use super::action::LoggedAction;

const CARDS_CHANGED: &str = "the log was saved with another card registry, \
     so the replay may play a card that changed since";

/// A game from the moment it started: the state once every pregame decision
/// was made, and every action taken after that in order.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "nothing in the server reads the log yet")
)]
#[derive(Debug, Clone)]
pub struct GameLog {
    pub starting_state: GameState,
    pub actions: Vec<LoggedAction>,
}

/// An action in the log that the engine refused while replaying it.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "nothing in the server reads the log yet")
)]
#[derive(Debug, Error)]
#[error("action {sequence} of the log was refused: {source}")]
pub struct ReplayError {
    pub sequence: usize,
    #[source]
    pub source: ActionError,
}

/// Whether the game has left the lobby and the pregame decisions, so that
/// its state can start the log.
pub fn has_started(status: GameStatus) -> bool {
    matches!(status, GameStatus::InProgress | GameStatus::Finished)
}

/// Rebuilds the game by applying each logged action to the starting state
/// through the engine.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "nothing in the server reads the log yet")
)]
pub fn replay(log: &GameLog) -> Result<GameState, ReplayError> {
    if log.starting_state.card_registry.differs_from_registry() {
        tracing::warn!(
            game_id = %log.starting_state.game_id,
            "{CARDS_CHANGED}"
        );
    }
    let mut state = log.starting_state.clone();
    for (sequence, action) in log.actions.iter().enumerate() {
        action
            .apply(&mut state)
            .map_err(|source| ReplayError { sequence, source })?;
    }
    Ok(state)
}
