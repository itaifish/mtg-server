use crate::engine::state_based::check_new_step;
use crate::game::card::PlayerId;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AutoPassMode, CombatState, GameState, GameStatus};

use super::combat::{must_declare_attackers, MUST_ATTACK};
use super::legality::{check_priority, illegal, validate_player};
use super::resolve::resolve_top_of_stack;
use super::{check_state_and_triggers, ActionError};

/// One request passes priority at most this many times, so two players
/// whose auto-pass modes never stop cannot keep the server in a loop.
const MAX_AUTO_PASSES: usize = 1000;

pub(crate) const BLOCKERS_NOT_DECLARED: &str = "the defending player must declare blockers first";

/// CR 509.1: the declare blockers turn-based action happens before the
/// active player receives priority. Passing cannot skip it.
fn waiting_for_blockers(state: &GameState) -> bool {
    matches!(state.phase, Phase::Combat(CombatStep::DeclareBlockers))
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| !combat.attackers.is_empty() && !combat.blockers_declared)
}

/// CR 508.1, 508.8: the active player who passes in the declare attackers
/// step without declaring attackers declares none, so the other players
/// may then cast spells in that step.
fn declare_no_attackers_on_pass(state: &mut GameState, player_id: &str) {
    let declares = matches!(state.phase, Phase::Combat(CombatStep::DeclareAttackers))
        && state.combat.is_none()
        && state.active_player().id == player_id;
    if declares {
        state.combat = Some(CombatState::default());
    }
}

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
    // CR 508.1d: a pass that would declare no attackers is illegal while a
    // creature of the player must attack.
    if must_declare_attackers(state, player_id) {
        return Err(illegal(MUST_ATTACK));
    }

    state.record_action();
    declare_no_attackers_on_pass(state, player_id);

    let all_passed = state.pass_priority_to_next(player_id);
    tracing::info!(player_id, all_passed, "passed priority");

    if all_passed {
        // CR 509.1: declaring blockers is the first action of the step. The
        // players may pass to one another, but they cannot pass the step.
        if waiting_for_blockers(state) {
            check_state_and_triggers(state);
            return Err(illegal(BLOCKERS_NOT_DECLARED));
        }
        if state.stack.is_empty() {
            state.advance_phase();
            check_new_step(state);
            return Ok(());
        }
        let step = (state.turn_number, state.phase);
        resolve_top_of_stack(state)?;
        state.reset_priority_to_active();
        // CR 723.1d: an effect that ended the turn put the game in the
        // cleanup step, which gets the checks of a new step.
        if step != (state.turn_number, state.phase) {
            check_new_step(state);
            return Ok(());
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
        if state.status != GameStatus::InProgress
            || state.pending_decision.is_some()
            || waiting_for_blockers(state)
        {
            clear_finished_auto_passes(state);
            return Ok(());
        }
        let priority_id = state.priority_player().id.clone();
        if !state.should_auto_pass(&priority_id) || must_declare_attackers(state, &priority_id) {
            state.close_entry_before_priority();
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
