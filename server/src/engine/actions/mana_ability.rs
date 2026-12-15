use crate::game::ability::{AbilityEffect, ActivatedAbility};
use crate::game::card::ObjectId;
use crate::game::state::{GameState, ResolutionContext};

use super::ability_cost::pay_fixed_costs;
use super::activate::mana_produced;
use super::legality::{check_mana_ability, validate_player};
use super::resolve::resolve_without_stack;
use super::{check_state_and_triggers, ActionError};

const NON_MANA_EFFECT: &str = "a mana ability that does not add mana";

/// CR 605.3b: a mana ability does not use the stack and resolves as soon as
/// it is activated.
pub fn activate_mana_ability(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    ability_index: usize,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let ability = check_mana_ability(state, player_id, object_id, ability_index)?;
    produce_mana(state, player_id, object_id, &ability)?;
    state.record_action();
    check_state_and_triggers(state);
    Ok(())
}

/// CR 605.3a: pays the costs of a mana ability and resolves it. The caller
/// has checked that the player may activate it now.
pub(crate) fn produce_mana(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    ability: &ActivatedAbility,
) -> Result<(), ActionError> {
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

    if let AbilityEffect::AddManaWithEffect { effect, .. } = &ability.effect {
        let context = ResolutionContext {
            controller: player_id.to_string(),
            source_id: object_id,
            targets: vec![],
            x: 0,
        };
        resolve_without_stack(state, effect, &context)?;
    }
    Ok(())
}
