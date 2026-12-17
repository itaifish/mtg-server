use crate::engine::triggers::is_trigger_decision;
use crate::game::state::{GameState, GameStatus};

use super::legality::validate_player;
use super::{check_state_and_triggers, ActionError};

const LAST_PLAYER_STANDING: usize = 1;
pub(crate) const GAME_IS_OVER: &str = "the game is over";
pub(crate) const ALREADY_LOST: &str = "the player has already lost";

/// A player still in a game that has not ended can concede.
pub(crate) fn check_concede(state: &GameState, player_id: &str) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    if state.status == GameStatus::Finished {
        return Err(ActionError::Illegal(GAME_IS_OVER.into()));
    }
    if state
        .get_player(player_id)
        .is_some_and(|player| player.has_lost)
    {
        return Err(ActionError::Illegal(ALREADY_LOST.into()));
    }
    Ok(())
}

/// CR 104.3a: a player can concede at any time, even while the game waits
/// on a choice.
pub fn concede(state: &mut GameState, player_id: &str) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    if state.status == GameStatus::Finished {
        return Err(ActionError::Illegal(GAME_IS_OVER.into()));
    }
    if state
        .get_player(player_id)
        .is_some_and(|player| player.has_lost)
    {
        return Err(ActionError::Illegal(ALREADY_LOST.into()));
    }

    // A choice that the player who leaves had to make has no one to answer
    // it. A choice of the modes or targets of a trigger is asked again,
    // because the abilities that wait and the legal targets change when a
    // player leaves.
    let drops_decision = state
        .pending_decision
        .as_ref()
        .is_some_and(|decision| decision.player_id == player_id || is_trigger_decision(decision));
    if drops_decision {
        state.pending_decision = None;
        // CR 603.6a: the work that waited on the choice is gone, so the
        // permanents that entered before it get the events of their entry.
        state.finish_simultaneous_entry();
    }

    state.eliminate_player(player_id);
    state.record_action();

    // CR 104.2a
    if state.alive_count() <= LAST_PLAYER_STANDING {
        state.status = GameStatus::Finished;
    }

    check_state_and_triggers(state);
    Ok(())
}
