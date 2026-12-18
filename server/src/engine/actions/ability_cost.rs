use crate::game::ability::{only_payment, AbilityCost};
use crate::game::card::{CardType, ObjectId};
use crate::game::counter::CounterType;
use crate::game::event::{object_matches_filters, object_matches_filters_from};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaCost, ManaSymbol, SymbolPayment};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::legality::{
    illegal, life_payment_refusal, ALREADY_TAPPED, NOT_IN_HAND, NOT_ON_BATTLEFIELD,
    OBJECT_NOT_FOUND, SUMMONING_SICK,
};
use super::ActionError;

pub(crate) const NOT_ENOUGH_OBJECTS: &str = "not enough objects to pay this cost";
pub(crate) const NO_LOYALTY_LEFT: &str = "not enough loyalty counters";
pub(crate) const MANA_PAYMENT_REQUIRED: &str = "this mana cost needs an explicit manaPayment";
const ZERO_MANA: ManaSymbol = ManaSymbol::Generic(0);
pub(crate) const NOT_ENOUGH_ENERGY: &str = "not enough energy";
pub(crate) const NOT_ENOUGH_COUNTERS: &str = "not enough counters";

/// Whether every cost can be paid now. A cost that needs a choice passes
/// when there are enough legal objects to choose.
pub(crate) fn can_pay_costs(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    costs: &[AbilityCost],
) -> Result<(), ActionError> {
    costs
        .iter()
        .try_for_each(|cost| check_cost(state, player_id, source_id, cost))
}

fn check_cost(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    cost: &AbilityCost,
) -> Result<(), ActionError> {
    let source = state.objects.get(&source_id);
    let (is_payable, reason) = match cost {
        AbilityCost::TapSelf => return check_tap(state, source_id),
        AbilityCost::Mana(cost) => return check_mana(state, player_id, source_id, cost),
        AbilityCost::PayLife(amount) => (
            state.can_pay_life(player_id, *amount),
            life_payment_refusal(state, player_id),
        ),
        // CR 701.21a: a player sacrifices a permanent they control.
        AbilityCost::SacrificeSelf => (
            state.battlefield.contains(&source_id)
                && source.is_some_and(|card| card.controller() == player_id),
            NOT_ON_BATTLEFIELD,
        ),
        // CR 701.43c
        AbilityCost::ExertSelf => (state.battlefield.contains(&source_id), NOT_ON_BATTLEFIELD),
        AbilityCost::ExileSelf => (state.find_zone(source_id).is_some(), OBJECT_NOT_FOUND),
        AbilityCost::Sacrifice { count, .. }
        | AbilityCost::ExileFromGraveyard { count, .. }
        | AbilityCost::Discard(count)
        | AbilityCost::ExileFromHand(count) => (
            cost_choices(state, player_id, source_id, cost, &[]).len() >= *count as usize,
            NOT_ENOUGH_OBJECTS,
        ),
        AbilityCost::PayEnergy(amount) => (
            state
                .get_player(player_id)
                .is_some_and(|player| player.energy >= *amount),
            NOT_ENOUGH_ENERGY,
        ),
        AbilityCost::RemoveCounters { counter, count } => (
            source.is_some_and(|card| card.counter_count(counter) >= *count),
            NOT_ENOUGH_COUNTERS,
        ),
        AbilityCost::TapAnotherCreature
        | AbilityCost::ReturnUnblockedAttacker
        | AbilityCost::ReturnLandToHand => (
            !cost_choices(state, player_id, source_id, cost, &[]).is_empty(),
            NOT_ENOUGH_OBJECTS,
        ),
        AbilityCost::DiscardSelf => (state.is_in_hand(player_id, source_id), NOT_IN_HAND),
        AbilityCost::RemoveCountersAmong { counter, count } => (
            counters_among(state, player_id, counter) >= *count,
            NOT_ENOUGH_COUNTERS,
        ),
        // CR 606.4: a cost that adds counters can always be paid.
        AbilityCost::Loyalty(change) => (
            *change >= 0
                || source.is_some_and(|card| card.total_loyalty() >= change.unsigned_abs()),
            NO_LOYALTY_LEFT,
        ),
    };
    is_payable.then_some(()).ok_or_else(|| illegal(reason))
}

fn check_tap(state: &GameState, source_id: ObjectId) -> Result<(), ActionError> {
    let card = state
        .objects
        .get(&source_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
    if card.tapped {
        return Err(illegal(ALREADY_TAPPED));
    }
    // CR 302.6, 702.10c
    let is_sick_creature = card.summoning_sick
        && state.effective_card(source_id).is_some_and(|effective| {
            effective.is_creature() && !effective.has_keyword(&Keyword::Haste)
        });
    if is_sick_creature {
        return Err(illegal(SUMMONING_SICK));
    }
    Ok(())
}

/// A cost with one possible payment is checked against the mana pool. A
/// cost that the player has to choose a payment for is checked as it is
/// paid.
fn check_mana(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    cost: &ManaCost,
) -> Result<(), ActionError> {
    let Some(payment) = implied_payment(cost) else {
        return Ok(());
    };
    let purpose = state.ability_purpose(source_id);
    state
        .get_player(player_id)
        .map(|player| player.mana_pool.clone())
        .unwrap_or_default()
        .try_pay_for(cost, &payment, &purpose)
        .map(|_| ())
        .map_err(|error| illegal(&error.to_string()))
}

/// The objects the player can choose to pay `cost`, without the ones in
/// `already`. Empty for a cost that needs no choice.
pub(crate) fn cost_choices(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    cost: &AbilityCost,
    already: &[ObjectId],
) -> Vec<ObjectId> {
    let candidates: Vec<ObjectId> = match cost {
        AbilityCost::Discard(_) | AbilityCost::ExileFromHand(_) => state
            .player_zones
            .get(player_id)
            .map(|zones| zones.hand.iter().copied().collect())
            .unwrap_or_default(),
        AbilityCost::Sacrifice { filters, .. } => state
            .battlefield
            .iter()
            .filter(|object_id| {
                state
                    .objects
                    .get(object_id)
                    .is_some_and(|card| card.controller() == player_id)
                    && object_matches_filters_from(state, **object_id, filters, Some(source_id))
            })
            .copied()
            .collect(),
        AbilityCost::ExileFromGraveyard { filters, .. } => state
            .player_zones
            .get(player_id)
            .map(|zones| {
                zones
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|card| object_matches_filters(state, *card, filters))
                    .collect()
            })
            .unwrap_or_default(),
        AbilityCost::TapAnotherCreature => state
            .battlefield
            .iter()
            .filter(|object_id| {
                **object_id != source_id
                    && state.objects.get(object_id).is_some_and(|card| {
                        card.controller() == player_id
                            && !card.tapped
                            && state
                                .effective_card(**object_id)
                                .is_some_and(|effective| effective.is_creature())
                    })
            })
            .copied()
            .collect(),
        AbilityCost::ReturnUnblockedAttacker => state.unblocked_attackers_of(player_id),
        AbilityCost::ReturnLandToHand => state
            .battlefield
            .iter()
            .filter(|object_id| {
                state.objects.get(object_id).is_some_and(|card| {
                    card.controller() == player_id
                        && state
                            .effective_card(**object_id)
                            .is_some_and(|effective| effective.card_types.contains(&CardType::Land))
                })
            })
            .copied()
            .collect(),
        _ => vec![],
    };
    candidates
        .into_iter()
        .filter(|object_id| !already.contains(object_id))
        .collect()
}

/// Pays every cost that needs no choice by the player. Nothing is paid if a
/// cost cannot be paid.
pub(crate) fn pay_fixed_costs(
    state: &mut GameState,
    player_id: &str,
    source_id: ObjectId,
    costs: &[AbilityCost],
) -> Result<(), ActionError> {
    if let Some(cost) = costs.iter().find(|cost| cost.needs_choice()) {
        return Err(ActionError::Unimplemented(format!("the cost {cost:?}")));
    }
    pay_costs(state, player_id, source_id, costs, &[], None)
}

/// Pays every cost. Nothing is paid if a cost cannot be paid. `chosen`
/// holds the objects for the costs that need a choice, one list for each
/// such cost in the order of the costs. `mana_payment` is absent for a mana
/// cost with one possible payment.
pub(crate) fn pay_costs(
    state: &mut GameState,
    player_id: &str,
    source_id: ObjectId,
    costs: &[AbilityCost],
    chosen: &[Vec<ObjectId>],
    mana_payment: Option<&[SymbolPayment]>,
) -> Result<(), ActionError> {
    can_pay_costs(state, player_id, source_id, costs)?;
    // The mana is paid first, since it is the one cost that can still fail.
    for cost in costs {
        if let AbilityCost::Mana(cost) = cost {
            pay_mana(state, player_id, source_id, cost, mana_payment)?;
        }
    }

    let mut choices = chosen.iter();
    for cost in costs {
        match cost {
            AbilityCost::Mana(_) => {}
            AbilityCost::TapSelf => {
                state.tap_permanent(source_id);
            }
            AbilityCost::SacrificeSelf => state.sacrifice(player_id, source_id),
            AbilityCost::Sacrifice { .. } => {
                for object_id in choices.next().into_iter().flatten() {
                    state.sacrifice(player_id, *object_id);
                }
            }
            AbilityCost::ExileFromGraveyard { .. } => {
                for object_id in choices.next().into_iter().flatten() {
                    if in_graveyard_of(state, player_id, *object_id) {
                        state.move_object(*object_id, ZoneType::Exile);
                    }
                }
            }
            // CR 113.6m: the card moves from wherever it is to exile.
            AbilityCost::ExileSelf => {
                state.move_object(source_id, ZoneType::Exile);
            }
            AbilityCost::PayLife(amount) => {
                state.pay_life(player_id, *amount);
            }
            AbilityCost::Discard(_) => {
                for object_id in choices.next().into_iter().flatten() {
                    if state.is_in_hand(player_id, *object_id) {
                        state.move_object(*object_id, ZoneType::Graveyard);
                    }
                }
            }
            AbilityCost::ExileFromHand(_) => {
                for object_id in choices.next().into_iter().flatten() {
                    if state.is_in_hand(player_id, *object_id) {
                        state.move_object(*object_id, ZoneType::Exile);
                    }
                }
            }
            AbilityCost::PayEnergy(amount) => {
                state.pay_energy(player_id, *amount);
            }
            AbilityCost::RemoveCounters { counter, count } => {
                if let Some(card) = state.objects.get_mut(&source_id) {
                    card.remove_counters(counter, *count);
                }
            }
            AbilityCost::TapAnotherCreature => {
                let chosen_id = choices.next().and_then(|chosen| chosen.first()).copied();
                if let Some(chosen_id) = chosen_id {
                    tap_cost_creature(state, source_id, chosen_id);
                }
            }
            AbilityCost::RemoveCountersAmong { counter, count } => {
                remove_counters_among(state, player_id, counter, *count);
            }
            // CR 606.4
            AbilityCost::Loyalty(change) => {
                if let Some(card) = state.objects.get_mut(&source_id) {
                    match u32::try_from(*change) {
                        Ok(added) => card.add_counters(CounterType::Loyalty, added),
                        Err(_) => card.remove_loyalty(change.unsigned_abs()),
                    }
                }
            }
            AbilityCost::ExertSelf => state.exert(source_id),
            AbilityCost::DiscardSelf => {
                state.move_object(source_id, ZoneType::Graveyard);
            }
            AbilityCost::ReturnUnblockedAttacker => {
                let chosen_id = choices.next().and_then(|chosen| chosen.first()).copied();
                if let Some(chosen_id) = chosen_id {
                    state.return_attacker_for(source_id, chosen_id);
                }
            }
            AbilityCost::ReturnLandToHand => {
                for object_id in choices.next().into_iter().flatten() {
                    if state.battlefield.contains(object_id) {
                        state.move_object(*object_id, ZoneType::Hand);
                    }
                }
            }
        }
    }
    Ok(())
}

fn in_graveyard_of(state: &GameState, player_id: &str, object_id: ObjectId) -> bool {
    state
        .player_zones
        .get(player_id)
        .is_some_and(|zones| zones.graveyard.contains(&object_id))
}

/// Taps the creature and records its power for the ability that reads it.
fn tap_cost_creature(state: &mut GameState, source_id: ObjectId, chosen_id: ObjectId) {
    let power = state
        .effective_card(chosen_id)
        .and_then(|card| card.power)
        .unwrap_or(0)
        .max(0) as u32;
    if let Some(card) = state.objects.get_mut(&chosen_id) {
        card.tapped = true;
    }
    state
        .turn_trackers
        .last_cost_tapped_power
        .insert(source_id, power);
}

/// Removes `count` counters in total from the permanents of the player, in
/// battlefield order.
fn remove_counters_among(
    state: &mut GameState,
    player_id: &str,
    counter: &CounterType,
    count: u32,
) {
    let mut remaining = count;
    let candidates: Vec<ObjectId> = state
        .battlefield
        .iter()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
        })
        .copied()
        .collect();
    for object_id in candidates {
        if remaining == 0 {
            break;
        }
        if let Some(card) = state.objects.get_mut(&object_id) {
            remaining -= card.remove_counters(counter, remaining);
        }
    }
}

/// CR 602.2b: the mana payment sent with an activation must pay its
/// mana cost from the pool, before any choice of the activation is asked.
/// A cost paid as the choices end must not turn out unpayable then.
pub(crate) fn check_mana_payment(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    costs: &[AbilityCost],
    mana_payment: Option<&[SymbolPayment]>,
) -> Result<(), ActionError> {
    let mut pool = state
        .get_player(player_id)
        .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?
        .mana_pool
        .clone();
    let purpose = state.ability_purpose(source_id);
    for cost in costs {
        let AbilityCost::Mana(cost) = cost else {
            continue;
        };
        let payment = mana_payment
            .map(<[SymbolPayment]>::to_vec)
            .or_else(|| implied_payment(cost))
            .ok_or_else(|| illegal(MANA_PAYMENT_REQUIRED))?;
        pool.try_pay_for(cost, &payment, &purpose)
            .map_err(|error| illegal(&error.to_string()))?;
    }
    Ok(())
}

fn pay_mana(
    state: &mut GameState,
    player_id: &str,
    source_id: ObjectId,
    cost: &ManaCost,
    payment: Option<&[SymbolPayment]>,
) -> Result<(), ActionError> {
    let purpose = state.ability_purpose(source_id);
    let payment = payment
        .map(<[SymbolPayment]>::to_vec)
        .or_else(|| implied_payment(cost))
        .ok_or_else(|| illegal(MANA_PAYMENT_REQUIRED))?;
    state
        .get_player_mut(player_id)
        .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?
        .mana_pool
        .try_pay_for(cost, &payment, &purpose)
        .map(|_| ())
        .map_err(|error| illegal(&error.to_string()))
}

/// The mana costs of an ability, for the legal action.
pub(crate) fn mana_costs(costs: &[AbilityCost]) -> Vec<ManaCost> {
    costs
        .iter()
        .filter_map(|cost| match cost {
            AbilityCost::Mana(cost) => Some(cost.clone()),
            _ => None,
        })
        .collect()
}

fn counters_among(state: &GameState, player_id: &str, counter: &CounterType) -> u32 {
    state
        .battlefield
        .iter()
        .filter_map(|object_id| state.objects.get(object_id))
        .filter(|card| card.controller() == player_id)
        .map(|card| card.counter_count(counter))
        .sum()
}

/// The payment of a cost that can be paid only one way. A {0}, such as
/// Lotus Bloom's suspend cost, is paid with no mana (CR 107.4d, 118.5).
fn implied_payment(cost: &ManaCost) -> Option<Vec<SymbolPayment>> {
    if !cost.symbols.is_empty() && cost.symbols.iter().all(|symbol| *symbol == ZERO_MANA) {
        let nothing = SymbolPayment { paid_with: vec![] };
        return Some(vec![nothing; cost.symbols.len()]);
    }
    only_payment(cost)
}
