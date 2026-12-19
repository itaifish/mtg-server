use std::mem;

use crate::game::ability::{AbilityCost, AbilityEffect, ActivatedAbility};
use crate::game::card::ObjectId;
use crate::game::state::{GameState, ResolutionContext};

use super::ability_cost::{cost_choices, pay_costs, pay_fixed_costs, NOT_ENOUGH_OBJECTS};
use super::activate::mana_produced;
use super::legality::{check_mana_ability, illegal, validate_player};
use super::resolve::resolve_without_stack;
use super::{check_state_and_triggers, ActionError};

const NON_MANA_EFFECT: &str = "a mana ability that does not add mana";
pub(crate) const CHOSEN_CANNOT_PAY: &str = "the chosen permanent cannot pay this cost";

/// What the player says about a cost of a mana ability that sacrifices a
/// permanent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SacrificeChoice {
    /// CR 602.2b, 601.2h: the permanent the player sacrifices. `None` lets
    /// the engine pick.
    pub chosen_permanent: Option<ObjectId>,
    /// CR 605.3a: the object whose spell or ability the mana is for. Its
    /// cost must still be payable (CR 601.2h), so the mana ability never
    /// sacrifices it.
    pub paying_for: Option<ObjectId>,
}

/// Activates a mana ability with no choice by the player.
#[cfg(any(test, feature = "test-support"))]
pub fn activate_mana_ability(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    ability_index: usize,
) -> Result<(), ActionError> {
    let choice = SacrificeChoice::default();
    activate_mana_ability_with_choice(state, player_id, object_id, ability_index, choice)
}

/// CR 605.3b: a mana ability does not use the stack and resolves as soon as
/// it is activated.
pub fn activate_mana_ability_with_choice(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    ability_index: usize,
    choice: SacrificeChoice,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let ability = check_mana_ability(state, player_id, object_id, ability_index)?;
    produce_mana_with_choice(state, player_id, object_id, &ability, choice)?;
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
    let choice = SacrificeChoice::default();
    produce_mana_with_choice(state, player_id, object_id, ability, choice)
}

fn produce_mana_with_choice(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    ability: &ActivatedAbility,
    choice: SacrificeChoice,
) -> Result<(), ActionError> {
    // The amount is read before the costs are paid, since a cost can move
    // the source.
    let produced = mana_produced(state, player_id, object_id, &ability.effect);
    if produced.is_empty() {
        return Err(ActionError::Unimplemented(NON_MANA_EFFECT.into()));
    }

    pay_mana_ability_costs(state, player_id, object_id, &ability.costs, choice)?;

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
            source_stay: None,
        };
        resolve_without_stack(state, effect, &context)?;
    }
    Ok(())
}

/// CR 602.2b, 601.2h: every permanent the player may sacrifice to pay the
/// costs of a mana ability, in battlefield order.
pub(crate) fn mana_ability_sacrifice_candidates(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    costs: &[AbilityCost],
) -> Vec<ObjectId> {
    let mut candidates = vec![];
    for cost in costs {
        if !matches!(cost, AbilityCost::Sacrifice { .. }) {
            continue;
        }
        for candidate in cost_choices(state, player_id, object_id, cost, &candidates) {
            candidates.push(candidate);
        }
    }
    candidates
}

/// CR 602.2b, 601.2h: pays the costs of a mana ability. The permanent the
/// player chose pays a sacrifice cost. For the rest, the engine takes the
/// tapped permanents first and then the oldest, since a mana ability
/// resolves with no decision.
fn pay_mana_ability_costs(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    costs: &[AbilityCost],
    choice: SacrificeChoice,
) -> Result<(), ActionError> {
    let sacrifices_only = costs
        .iter()
        .filter(|cost| cost.needs_choice())
        .all(|cost| matches!(cost, AbilityCost::Sacrifice { .. }));
    if !sacrifices_only || !costs.iter().any(AbilityCost::needs_choice) {
        return pay_fixed_costs(state, player_id, object_id, costs);
    }
    let mut chosen: Vec<Vec<ObjectId>> = vec![];
    let mut unused_choice = choice.chosen_permanent;
    for cost in costs {
        let AbilityCost::Sacrifice { count, .. } = cost else {
            continue;
        };
        let count = *count as usize;
        let unavailable: Vec<ObjectId> = chosen
            .iter()
            .flatten()
            .copied()
            .chain(choice.paying_for)
            .collect();
        let mut candidates = cost_choices(state, player_id, object_id, cost, &unavailable);
        candidates.sort_by_key(|candidate| {
            let is_chosen = unused_choice == Some(*candidate);
            let untapped = state
                .objects
                .get(candidate)
                .is_some_and(|card| !card.tapped);
            (!is_chosen, untapped, *candidate)
        });
        candidates.truncate(count);
        if candidates.len() < count {
            return Err(illegal(NOT_ENOUGH_OBJECTS));
        }
        if unused_choice.is_some_and(|candidate| candidates.contains(&candidate)) {
            unused_choice = None;
        }
        chosen.push(candidates);
    }
    if unused_choice.is_some() {
        return Err(illegal(CHOSEN_CANNOT_PAY));
    }
    pay_costs(state, player_id, object_id, costs, &chosen, None)
}

#[cfg(test)]
mod tests_sacrifice_choice;
