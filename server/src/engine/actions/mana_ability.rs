use crate::game::ability::AbilityEffect;
use crate::game::card::ObjectId;
use crate::game::state::GameState;

use super::legality::{check_mana_ability, pay_costs, validate_player};
use super::ActionError;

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
    let AbilityEffect::AddMana(productions) = &ability.effect else {
        return Err(ActionError::Unimplemented(NON_MANA_EFFECT.into()));
    };

    pay_costs(state, player_id, object_id, &ability.costs)?;

    for production in productions {
        match &production.restriction {
            None => state.add_mana(player_id, production.mana_type, production.amount),
            Some(restriction) => state.add_mana_restricted(
                player_id,
                production.mana_type,
                production.amount,
                restriction.clone(),
            ),
        }
    }

    state.record_action();
    Ok(())
}
