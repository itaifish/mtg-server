use crate::game::ability::ActivatedAbility;
use crate::game::card::ObjectId;
use crate::game::mana::ManaRestriction;
use crate::game::state::GameState;

use super::activate::{ability_at, ability_controller, can_pay_costs, mana_produced};
use super::legality::{check_priority, illegal, validate_player};
use super::{check_state_and_triggers, ActionError};

const NOT_ON_BATTLEFIELD: &str = "object is not on the battlefield";
const NOT_A_MANA_ABILITY: &str = "not a mana ability";

/// CR 605.3b: a mana ability does not use the stack and resolves as soon as
/// it is activated.
pub fn activate_mana_ability(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    ability_index: usize,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    check_priority(state, player_id)?;
    if !state.battlefield.contains(&object_id) {
        return Err(illegal(NOT_ON_BATTLEFIELD));
    }
    if ability_controller(state, object_id).as_deref() != Some(player_id) {
        return Err(illegal(super::legality::NOT_YOUR_PERMANENT));
    }
    let (_, ability) = ability_at(state, object_id, ability_index)?;
    if !ability.is_mana_ability {
        return Err(illegal(NOT_A_MANA_ABILITY));
    }
    can_pay_costs(state, player_id, object_id, &ability.costs)?;

    let produced = mana_produced(state, player_id, object_id, &ability.effect);
    if produced.is_empty() {
        return Err(ActionError::Unimplemented(
            "a mana ability that does not add mana".into(),
        ));
    }
    pay_mana_costs(state, player_id, object_id, &ability)?;

    for production in produced {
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
    check_state_and_triggers(state);
    Ok(())
}

fn pay_mana_costs(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    ability: &ActivatedAbility,
) -> Result<(), ActionError> {
    for cost in &ability.costs {
        match cost {
            crate::game::ability::AbilityCost::TapSelf => {
                if let Some(card) = state.objects.get_mut(&object_id) {
                    card.tapped = true;
                }
            }
            crate::game::ability::AbilityCost::Mana(cost) => {
                let payment = crate::game::ability::only_payment(cost)
                    .ok_or_else(|| illegal("this mana cost needs an explicit manaPayment"))?;
                let is_colorless_eldrazi = state.objects.get(&object_id).is_some_and(|card| {
                    card.definition.colors.is_empty()
                        && card
                            .definition
                            .subtypes
                            .iter()
                            .any(|subtype| subtype == "Eldrazi")
                });
                let player = state
                    .get_player_mut(player_id)
                    .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?;
                player
                    .mana_pool
                    .try_pay_for(cost, &payment, &|restriction| {
                        is_colorless_eldrazi
                            && matches!(restriction, ManaRestriction::EldraziSpellOrAbility)
                    })
                    .map_err(|error| illegal(&error.to_string()))?;
            }
            crate::game::ability::AbilityCost::SacrificeSelf => {
                state.send_to_graveyard(object_id);
            }
            crate::game::ability::AbilityCost::PayLife(amount) => {
                if !state.pay_life(player_id, *amount) {
                    return Err(illegal(super::legality::NOT_ENOUGH_LIFE));
                }
            }
            crate::game::ability::AbilityCost::PayEnergy(amount) => {
                if !state.pay_energy(player_id, *amount) {
                    return Err(illegal("not enough energy"));
                }
            }
            crate::game::ability::AbilityCost::RemoveCounters { counter, count } => {
                if let Some(card) = state.objects.get_mut(&object_id) {
                    card.remove_counters(counter, *count);
                }
            }
            crate::game::ability::AbilityCost::ExertSelf => {
                state.turn_trackers.exerted.insert(object_id);
            }
            unsupported => {
                return Err(ActionError::Unimplemented(format!(
                    "the cost {unsupported:?} on a mana ability"
                )))
            }
        }
    }
    Ok(())
}
