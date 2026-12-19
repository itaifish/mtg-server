use crate::game::ability::{AbilityCost, AbilityEffect, ActivatedAbility};
use crate::game::card::ObjectId;
use crate::game::mana::{ManaCost, SpendPurpose};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::ability_cost::can_pay_costs;
use super::cast::{automatic_payment, NOT_ENOUGH_MANA};
use super::legality::{check_activation_condition, illegal};
use super::mana_ability::produce_mana;
use super::ActionError;

/// A mana ability that only taps its source, which the engine can activate
/// for a player who agreed to pay a cost (CR 605.3a, 118.3).
struct TapSource {
    object_id: ObjectId,
    ability: ActivatedAbility,
    /// Mana abilities that also do something, such as deal damage, are
    /// tapped last.
    has_side_effect: bool,
}

/// CR 117.1d, 605.3a: a player who is asked to pay a mana cost as a spell or
/// ability resolves may activate mana abilities. The engine taps the
/// player's sources for them: abilities whose only cost is {T}, plain mana
/// first. Returns whether the cost could be paid.
pub(crate) fn can_pay_with_sources(state: &GameState, player_id: &str, cost: &ManaCost) -> bool {
    tap_and_pay(&mut state.clone(), player_id, cost).is_ok()
}

/// Pays `cost` from the pool, tapping sources as `can_pay_with_sources`
/// does. When the mana is not there the game is left as it was: no source
/// is tapped and no painland deals damage.
pub(crate) fn pay_with_sources(
    state: &mut GameState,
    player_id: &str,
    cost: &ManaCost,
) -> Result<(), ActionError> {
    let mut trial = state.clone();
    tap_and_pay(&mut trial, player_id, cost)?;
    *state = trial;
    Ok(())
}

/// Leaves the sources it tapped tapped when the cost cannot be paid, so it
/// runs only on a copy of the game.
fn tap_and_pay(state: &mut GameState, player_id: &str, cost: &ManaCost) -> Result<(), ActionError> {
    let mut sources = tap_sources(state, player_id).into_iter();
    loop {
        let pool = state
            .get_player(player_id)
            .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?
            .mana_pool
            .clone();
        if let Ok(payment) = automatic_payment(&pool, cost, 0, &SpendPurpose::Other) {
            return state
                .get_player_mut(player_id)
                .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?
                .mana_pool
                .try_pay_for(cost, &payment, &SpendPurpose::Other)
                .map(|_| ())
                .map_err(|error| illegal(&error.to_string()));
        }
        let source = sources.next().ok_or_else(|| illegal(NOT_ENOUGH_MANA))?;
        produce_mana(state, player_id, source.object_id, &source.ability)?;
    }
}

fn tap_sources(state: &GameState, player_id: &str) -> Vec<TapSource> {
    let mut sources: Vec<TapSource> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
        })
        .filter_map(|object_id| {
            let ability = state
                .effective_card(object_id)?
                .activated_abilities(ZoneType::Battlefield)
                .into_iter()
                .find(|ability| is_tap_source(state, player_id, object_id, ability))?;
            let has_side_effect = matches!(ability.effect, AbilityEffect::AddManaWithEffect { .. });
            Some(TapSource {
                object_id,
                ability,
                has_side_effect,
            })
        })
        .collect();
    sources.sort_by_key(|source| source.has_side_effect);
    sources
}

fn is_tap_source(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    ability: &ActivatedAbility,
) -> bool {
    ability.is_mana_ability
        && ability.costs == [AbilityCost::TapSelf]
        && state
            .activated_ability_prohibited(player_id, object_id, true)
            .is_none()
        && check_activation_condition(state, player_id, object_id, ability).is_ok()
        && can_pay_costs(state, player_id, object_id, &ability.costs).is_ok()
}
