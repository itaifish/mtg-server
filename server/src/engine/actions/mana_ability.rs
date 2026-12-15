use crate::game::card::ObjectId;
use crate::game::state::GameState;

use super::ability_cost::pay_fixed_costs;
use super::activate::mana_produced;
use super::legality::{check_mana_ability, validate_player};
use super::{check_state_and_triggers, ActionError};

const NON_MANA_EFFECT: &str = "a mana ability that does not add mana";

/// CR 605.3b: a mana ability does not use the stack and resolves as soon as
/// it is activated.
/// TODO: replacement effects and triggered abilities on mana production
pub fn activate_mana_ability(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    ability_index: usize,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let ability = check_mana_ability(state, player_id, object_id, ability_index)?;
    // The amount is read before the costs are paid, since a cost can move
    // the source.
    let produced = mana_produced(state, player_id, object_id, &ability.effect);
    if produced.is_empty() {
        return Err(ActionError::Unimplemented(NON_MANA_EFFECT.into()));
    }

    pay_fixed_costs(state, player_id, object_id, &ability.costs)?;

    for production in produced {
        match production.restriction {
            None => state.add_mana(player_id, production.mana_type, production.amount),
            Some(restriction) => state.add_mana_restricted(
                player_id,
                production.mana_type,
                production.amount,
                restriction,
            ),
        }
    }

    state.record_action();
    check_state_and_triggers(state);
    Ok(())
}
