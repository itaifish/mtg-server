use crate::game::card::ObjectId;
use crate::game::state::{DecisionAnswer, GameState};

use super::super::{check_state_and_triggers, process_auto_passes, ActionError};
use super::illegal;

pub(crate) const NOT_A_DAMAGE_DIVISION: &str =
    "the answer must name the creatures and players that get each point of damage";

/// CR 510.1c: records the attacking player's division of an attacker's
/// combat damage. The damage is dealt once every division is chosen.
pub(crate) fn answer_damage_division(
    state: &mut GameState,
    attacker: ObjectId,
    answer: DecisionAnswer,
) -> Result<(), ActionError> {
    let DecisionAnswer::Objects(division) = answer else {
        return Err(illegal(NOT_A_DAMAGE_DIVISION));
    };
    state
        .divide_combat_damage(attacker, division)
        .map_err(illegal)?;
    state.pending_decision = None;
    state.deal_combat_damage();
    state.record_action();
    check_state_and_triggers(state);
    process_auto_passes(state)
}
