use crate::game::card::PlayerId;
use crate::game::state::{AutoPassMode, GameState, GameStatus};

use super::legality::{check_priority, validate_player};
use super::resolve::resolve_top_of_stack;
use super::{check_state_and_triggers, ActionError};

/// One request passes priority at most this many times, so two players
/// whose auto-pass modes never stop cannot keep the server in a loop.
const MAX_AUTO_PASSES: usize = 1000;

/// CR 117.4: when every player passes in succession, the top of the stack
/// resolves, or the step ends if the stack is empty. Then passes for each
/// player whose auto-pass mode is on.
pub fn pass_priority(state: &mut GameState, player_id: &str) -> Result<(), ActionError> {
    pass_priority_once(state, player_id)?;
    process_auto_passes(state)
}

fn pass_priority_once(state: &mut GameState, player_id: &str) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    check_priority(state, player_id)?;

    state.record_action();

    let all_passed = state.pass_priority_to_next(player_id);
    tracing::info!(player_id, all_passed, "passed priority");

    if all_passed {
        if state.stack.is_empty() {
            state.advance_phase();
        } else {
            resolve_top_of_stack(state)?;
            state.reset_priority_to_active();
        }
    }

    check_state_and_triggers(state);
    Ok(())
}

/// Sets the mode, then passes if the player has priority and the mode is on.
pub fn set_auto_pass(
    state: &mut GameState,
    player_id: &str,
    mode: AutoPassMode,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    state.set_auto_pass(player_id, mode);
    process_auto_passes(state)
}

/// Passes priority for the player who has it while that player's auto-pass
/// mode is on. When it stops, turns off every mode whose stop condition is
/// met.
pub(crate) fn process_auto_passes(state: &mut GameState) -> Result<(), ActionError> {
    for _ in 0..MAX_AUTO_PASSES {
        if state.status != GameStatus::InProgress || state.pending_decision.is_some() {
            return Ok(());
        }
        let priority_id = state.priority_player().id.clone();
        if !state.should_auto_pass(&priority_id) {
            clear_finished_auto_passes(state);
            return Ok(());
        }
        pass_priority_once(state, &priority_id)?;
    }
    tracing::warn!(MAX_AUTO_PASSES, "auto-pass stopped at the pass limit");
    Ok(())
}

fn clear_finished_auto_passes(state: &mut GameState) {
    let finished: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|player| !state.should_auto_pass(&player.id))
        .map(|player| player.id.clone())
        .collect();
    for player_id in finished {
        state.clear_auto_pass(&player_id);
    }
}
