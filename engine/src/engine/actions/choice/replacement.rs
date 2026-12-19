use crate::game::replacement::{
    DamageReplacementId, PendingDamage, PendingZoneChange, ReplacementId,
};
use crate::game::state::{Continuation, DecisionAnswer, GameState, PendingDecision};

use super::super::legality::illegal;
use super::super::ActionError;
use super::{finish_decision, resume_continuation, ANSWER_NOT_LEGAL, NOT_A_MODE_CHOICE};

/// CR 616.1, 616.1f: applies the chosen replacement effect, then the game
/// goes on with the next effect that applies, the next waiting zone change,
/// or the work the zone change stopped.
pub(super) fn answer_zone_replacement(
    state: &mut GameState,
    change: PendingZoneChange,
    options: &[ReplacementId],
    answer: &DecisionAnswer,
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let DecisionAnswer::Modes(indices) = answer else {
        return Err(illegal(NOT_A_MODE_CHOICE));
    };
    let chosen = indices
        .first()
        .and_then(|index| options.get(usize::try_from(*index).ok()?))
        .copied()
        .ok_or_else(|| illegal(ANSWER_NOT_LEGAL))?;
    state.pending_decision = None;
    let Some(asked_again) = state.choose_zone_replacement(change, chosen, continuation.clone())
    else {
        state.pending_decision = Some(decision);
        return Err(illegal(ANSWER_NOT_LEGAL));
    };
    if asked_again || asks_next_choice(state, &continuation) {
        return finish_decision(state);
    }
    resume_continuation(state, continuation, decision)
}

/// CR 616.1, 616.1f: applies the chosen replacement or prevention effect
/// to the damage, then the game goes on with the next effect that applies,
/// the next waiting choice, or the work the damage stopped.
pub(super) fn answer_damage_replacement(
    state: &mut GameState,
    damage: PendingDamage,
    options: &[DamageReplacementId],
    answer: &DecisionAnswer,
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let DecisionAnswer::Modes(indices) = answer else {
        return Err(illegal(NOT_A_MODE_CHOICE));
    };
    let chosen = indices
        .first()
        .and_then(|index| options.get(usize::try_from(*index).ok()?))
        .copied()
        .ok_or_else(|| illegal(ANSWER_NOT_LEGAL))?;
    state.pending_decision = None;
    let Some(asked_again) = state.choose_damage_replacement(damage, chosen, continuation.clone())
    else {
        state.pending_decision = Some(decision);
        return Err(illegal(ANSWER_NOT_LEGAL));
    };
    if asked_again || asks_next_choice(state, &continuation) {
        return finish_decision(state);
    }
    resume_continuation(state, continuation, decision)
}

/// CR 616.1: asks about the next zone change or damage that waits on a
/// choice. Returns whether the game now waits on that decision.
fn asks_next_choice(state: &mut GameState, continuation: &Continuation) -> bool {
    let waiting = || continuation.clone();
    state.ask_zone_change_choice(waiting) || state.ask_damage_choice(waiting)
}
