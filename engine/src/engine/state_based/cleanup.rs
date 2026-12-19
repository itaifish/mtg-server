use crate::engine::actions::{check_state_and_triggers, process_auto_passes, ActionError};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, GameState, ZoneMove};

use super::check;

const NOT_A_DISCARD: &str = "the answer must name the cards to discard";

/// CR 704.3, 514.3a: performs the checks a new step needs before a player
/// gets priority. A cleanup step whose first check performs nothing and
/// leaves nothing waiting ends the turn, and the next turn's first step is
/// checked the same way.
pub(crate) fn check_new_step(state: &mut GameState) {
    loop {
        let performed = check(state);
        check_state_and_triggers(state);
        if !state.end_quiet_cleanup(performed) {
            return;
        }
    }
}

/// CR 514.1: the active player discards down to the maximum hand size. Then
/// the cleanup step goes on with CR 514.2 and 514.3a.
pub(crate) fn answer_cleanup_discard(
    state: &mut GameState,
    answer: DecisionAnswer,
) -> Result<(), ActionError> {
    let DecisionAnswer::Objects(targets) = answer else {
        return Err(ActionError::Illegal(NOT_A_DISCARD.into()));
    };
    let cards = targets
        .iter()
        .map(|target| match target {
            SpellTarget::Object(id) => Ok(*id),
            SpellTarget::Player(_) => Err(ActionError::Illegal(NOT_A_DISCARD.into())),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let discard = state
        .discard_to_hand_size(&cards)
        .map_err(|reason| ActionError::Illegal(reason.into()))?;
    state.record_action();
    if discard == ZoneMove::Moved {
        check_new_step(state);
    }
    process_auto_passes(state)
}
