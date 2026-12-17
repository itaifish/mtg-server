use std::mem;

use crate::game::ability::{AbilityCost, AbilityEffect, ActivatedAbility};
use crate::game::card::ObjectId;
use crate::game::state::{GameState, ResolutionContext};

use super::ability_cost::{cost_choices, pay_costs, pay_fixed_costs};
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
    // CR 601.2g, 603.3: a player activates mana abilities while casting a
    // spell, and an ability that triggers then goes on the stack after the
    // spell is cast. The engine takes mana abilities as separate actions
    // before the cast, so an ability that one of them triggers waits for
    // the player's next action that is not a mana ability.
    let held = mem::take(&mut state.pending_triggers);
    check_state_and_triggers(state);
    state.pending_triggers.extend(held);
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

    pay_mana_ability_costs(state, player_id, object_id, &ability.costs)?;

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

/// CR 605.3b: pays the costs of a mana ability. A cost that sacrifices
/// other permanents takes the tapped ones first and then the oldest: the
/// engine picks them, since a mana ability resolves with no decision.
fn pay_mana_ability_costs(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    costs: &[AbilityCost],
) -> Result<(), ActionError> {
    let sacrifices_only = costs
        .iter()
        .filter(|cost| cost.needs_choice())
        .all(|cost| matches!(cost, AbilityCost::Sacrifice { .. }));
    if !sacrifices_only || !costs.iter().any(AbilityCost::needs_choice) {
        return pay_fixed_costs(state, player_id, object_id, costs);
    }
    let mut chosen: Vec<Vec<ObjectId>> = vec![];
    for cost in costs {
        let AbilityCost::Sacrifice { count, .. } = cost else {
            continue;
        };
        let taken: Vec<ObjectId> = chosen.iter().flatten().copied().collect();
        let mut candidates = cost_choices(state, player_id, object_id, cost, &taken);
        candidates.sort_by_key(|candidate| {
            let untapped = state
                .objects
                .get(candidate)
                .is_some_and(|card| !card.tapped);
            (untapped, *candidate)
        });
        candidates.truncate(*count as usize);
        chosen.push(candidates);
    }
    pay_costs(state, player_id, object_id, costs, &chosen, None)
}
