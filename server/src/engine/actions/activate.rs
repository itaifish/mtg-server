use crate::game::ability::{
    all_activated, costs_text, only_payment, AbilityCost, AbilityEffect, ActivatedAbility,
    Activation,
};
use crate::game::card::{CardDefinition, ObjectId, PlayerId};
use crate::game::effect::{Effect, TargetKind};
use crate::game::event::card_matches_filters;
use crate::game::mana::{ManaCost, ManaProduction, ManaRestriction, SymbolPayment};
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::legality::{
    check_priority, check_sorcery_speed, check_targets, illegal, validate_player,
};
use super::selector::condition_holds;
use super::ActionError;

const NO_ABILITY_HERE: &str = "no such ability on this object";
const NOT_AN_ACTIVATED_ABILITY: &str = "ability is not an activated ability";
const MANA_ABILITY_ACTION: &str = "use the mana ability action for this ability";
const NO_SUCH_CHOICE: &str = "the chosen object cannot pay this cost";
const NOT_ENOUGH_OBJECTS: &str = "not enough objects to pay this cost";
const NOT_A_PERMANENT_YOU_CONTROL: &str = "you don't control this permanent";
const SOURCE_NOT_ON_BATTLEFIELD: &str = "the source of the ability is not on the battlefield";
const NO_LOYALTY_LEFT: &str = "not enough loyalty counters";
pub(crate) const LOYALTY_ALREADY_ACTIVATED: &str =
    "a loyalty ability of this permanent was already activated this turn";
const MANA_PAYMENT_REQUIRED: &str = "this mana cost needs an explicit manaPayment";
const NOT_ENOUGH_ENERGY: &str = "not enough energy";
const NOT_ENOUGH_COUNTERS: &str = "not enough counters";

/// CR 602.2: activates an ability that is not a mana ability. Costs that
/// need objects are asked as decisions before the ability goes on the stack.
pub fn activate_ability(
    state: &mut GameState,
    player_id: &str,
    source_id: ObjectId,
    ability_index: usize,
    targets: Vec<SpellTarget>,
    mana_payment: &[SymbolPayment],
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let activation = Activation {
        source_id,
        ability_index,
        targets,
        mana_payment: (!mana_payment.is_empty()).then(|| mana_payment.to_vec()),
        chosen: vec![],
    };
    let (_, ability) = ability_at(state, source_id, ability_index)?;
    check_activation(state, player_id, source_id, &ability)?;
    check_ability_targets(state, player_id, &ability, &activation.targets)?;
    can_pay_costs(state, player_id, source_id, &ability.costs)?;
    continue_activation(state, activation)
}

/// CR 602.2: the next cost choice, or the activation itself when every
/// choice has been made.
pub(crate) fn continue_activation(
    state: &mut GameState,
    activation: Activation,
) -> Result<(), ActionError> {
    let player_id =
        ability_controller(state, activation.source_id).ok_or_else(|| illegal(NO_ABILITY_HERE))?;
    let (_, ability) = ability_at(state, activation.source_id, activation.ability_index)?;

    if let Some((cost_index, choice_index, remaining)) =
        next_choice(&ability.costs, &activation.chosen)
    {
        let cost = &ability.costs[cost_index];
        let already = activation
            .chosen
            .get(choice_index)
            .cloned()
            .unwrap_or_default();
        let legal = cost_choices(state, &player_id, cost, &already)?;
        if (legal.len() as u32) < remaining {
            return Err(illegal(NOT_ENOUGH_OBJECTS));
        }
        let mut options = Vec::with_capacity(legal.len());
        let mut effects = Vec::with_capacity(legal.len());
        for object_id in legal {
            let mut next = activation.clone();
            while next.chosen.len() <= choice_index {
                next.chosen.push(vec![]);
            }
            next.chosen[choice_index].push(object_id);
            options.push(object_name(state, object_id));
            effects.push(Effect::ActivateChosen {
                activation: next,
                object_id,
            });
        }
        let continuation = Continuation::new(
            ResolutionContext {
                controller: player_id.clone(),
                source_id: activation.source_id,
                targets: activation.targets.iter().cloned().map(Some).collect(),
                x: 0,
            },
            vec![],
            ResolutionCompletion::Nothing,
            AnswerContinuation::ChooseOptions { options: effects },
        );
        state.pending_decision = Some(PendingDecision {
            player_id,
            kind: DecisionKind::ChooseMode {
                min: 1,
                max: 1,
                options,
            },
            prompt: format!("Choose an object to pay {}", cost.text()),
            continuation,
        });
        return Ok(());
    }

    finish_activation(state, &player_id, activation)
}

/// The cost index, choice index and remaining count of the next cost that
/// still needs objects chosen for it.
fn next_choice(costs: &[AbilityCost], chosen: &[Vec<ObjectId>]) -> Option<(usize, usize, u32)> {
    let mut choice_index = 0;
    for (index, cost) in costs.iter().enumerate() {
        let count = match cost {
            AbilityCost::Sacrifice { count, .. } | AbilityCost::Discard(count) => *count,
            _ => continue,
        };
        let done = chosen.get(choice_index).map_or(0, Vec::len) as u32;
        if done < count {
            return Some((index, choice_index, count - done));
        }
        choice_index += 1;
    }
    None
}

fn cost_choices(
    state: &GameState,
    player_id: &str,
    cost: &AbilityCost,
    already: &[ObjectId],
) -> Result<Vec<ObjectId>, ActionError> {
    let candidates: Vec<ObjectId> = match cost {
        AbilityCost::Discard(_) => state
            .player_zones
            .get(player_id)
            .map(|zones| zones.hand.iter().copied().collect())
            .unwrap_or_default(),
        AbilityCost::Sacrifice { filters, .. } => state
            .battlefield
            .iter()
            .filter(|object_id| {
                state.objects.get(object_id).is_some_and(|card| {
                    card.controller() == player_id
                        && card_matches_filters(&card.definition, filters)
                })
            })
            .copied()
            .collect(),
        _ => return Ok(vec![]),
    };
    Ok(candidates
        .into_iter()
        .filter(|object_id| !already.contains(object_id))
        .collect())
}

fn object_name(state: &GameState, object_id: ObjectId) -> String {
    state
        .objects
        .get(&object_id)
        .map(|card| card.definition.name.clone())
        .unwrap_or_else(|| format!("Object {object_id}"))
}

/// Resolves the object chosen for the next cost and continues the
/// activation. Called by the internal effect that the decision carries.
pub(crate) fn choose_cost_object(
    state: &mut GameState,
    activation: Activation,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    let Some(group) = activation.chosen.last() else {
        return Err(illegal(NO_SUCH_CHOICE));
    };
    if group.last() != Some(&object_id) {
        return Err(illegal(NO_SUCH_CHOICE));
    }
    continue_activation(state, activation)
}

fn finish_activation(
    state: &mut GameState,
    player_id: &str,
    activation: Activation,
) -> Result<(), ActionError> {
    let (_, ability) = ability_at(state, activation.source_id, activation.ability_index)?;
    check_activation(state, player_id, activation.source_id, &ability)?;

    let effect = match &ability.effect {
        AbilityEffect::Effect(effect) => (**effect).clone(),
        AbilityEffect::AddMana(_) | AbilityEffect::AddManaConditional { .. } => {
            return Err(illegal(MANA_ABILITY_ACTION))
        }
    };

    pay_costs(
        state,
        player_id,
        activation.source_id,
        &ability.costs,
        &activation.chosen,
        activation.mana_payment.as_deref(),
    )?;

    if ability.is_loyalty_ability() {
        // CR 606.3: the permanent's loyalty ability can be activated only
        // once each turn.
        state
            .turn_trackers
            .loyalty_activated
            .insert(activation.source_id);
    }

    let source_id = activation.source_id;
    state.stack.push(StackEntry {
        kind: StackEntryKind::Ability {
            source_id,
            effect,
            description: ability_description(&ability),
        },
        controller: player_id.to_string(),
        targets: activation.targets,
        mode_choices: vec![],
        x: 0,
    });
    // CR 117.3c: the activator receives priority and a new round starts.
    state.players_passed.clear();
    state.record_action();
    super::check_state_and_triggers(state);
    Ok(())
}

/// CR 602.2a: the activated ability `ability_index` of `source_id`, in the
/// zone it is in now.
pub(crate) fn ability_at(
    state: &GameState,
    source_id: ObjectId,
    ability_index: usize,
) -> Result<(ZoneType, ActivatedAbility), ActionError> {
    let (zone, _) = state
        .find_zone(source_id)
        .ok_or_else(|| illegal(NO_ABILITY_HERE))?;
    let card = state
        .objects
        .get(&source_id)
        .ok_or_else(|| illegal(NO_ABILITY_HERE))?;
    let ability = all_activated(&card.definition, zone)
        .into_iter()
        .nth(ability_index)
        .ok_or_else(|| illegal(NOT_AN_ACTIVATED_ABILITY))?;
    Ok((zone, ability))
}

fn check_activation(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    ability: &ActivatedAbility,
) -> Result<(), ActionError> {
    check_priority(state, player_id)?;
    let (zone, _) = state
        .find_zone(source_id)
        .ok_or_else(|| illegal(NO_ABILITY_HERE))?;
    let card = state
        .objects
        .get(&source_id)
        .ok_or_else(|| illegal(NO_ABILITY_HERE))?;
    if zone == ZoneType::Battlefield {
        if card.controller() != player_id {
            return Err(illegal(NOT_A_PERMANENT_YOU_CONTROL));
        }
    } else if card.owner != player_id {
        return Err(illegal(NOT_A_PERMANENT_YOU_CONTROL));
    }
    if ability.is_mana_ability {
        return Err(illegal(MANA_ABILITY_ACTION));
    }
    // CR 606.3
    if ability.is_sorcery_speed() {
        check_sorcery_speed(state, player_id)?;
    }
    if ability.is_loyalty_ability() && state.turn_trackers.loyalty_activated.contains(&source_id) {
        return Err(illegal(LOYALTY_ALREADY_ACTIVATED));
    }
    Ok(())
}

/// The effect of an activated ability has to have a legal target before it
/// can go on the stack.
pub(crate) fn check_ability_targets(
    state: &GameState,
    player_id: &str,
    ability: &ActivatedAbility,
    targets: &[SpellTarget],
) -> Result<(), ActionError> {
    let requirements = target_kinds(&ability.effect);
    check_targets(state, player_id, &requirements, targets)
}

pub(crate) fn ability_description(ability: &ActivatedAbility) -> String {
    let effect = match &ability.effect {
        AbilityEffect::AddMana(_) | AbilityEffect::AddManaConditional { .. } => "Add mana",
        AbilityEffect::Effect(effect) => effect.name(),
    };
    format!("{}: {effect}", costs_text(&ability.costs))
}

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
        .try_for_each(|cost| check_cost_payable(state, player_id, source_id, cost))
}

fn check_cost_payable(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    cost: &AbilityCost,
) -> Result<(), ActionError> {
    match cost {
        AbilityCost::TapSelf => {
            let card = state
                .objects
                .get(&source_id)
                .ok_or_else(|| illegal(NO_ABILITY_HERE))?;
            if card.tapped {
                return Err(illegal(super::legality::ALREADY_TAPPED));
            }
            // CR 302.6
            if card.is_summoning_sick()
                && card
                    .definition
                    .card_types
                    .contains(&crate::game::card::CardType::Creature)
            {
                return Err(illegal(super::legality::SUMMONING_SICK));
            }
            Ok(())
        }
        AbilityCost::Mana(cost) => {
            let Some(payment) = only_payment(cost) else {
                return Ok(());
            };
            let is_colorless_eldrazi = state.objects.get(&source_id).is_some_and(|card| {
                card.definition.colors.is_empty()
                    && card
                        .definition
                        .subtypes
                        .iter()
                        .any(|subtype| subtype == "Eldrazi")
            });
            let mut pool = state
                .get_player(player_id)
                .map(|player| player.mana_pool.clone())
                .unwrap_or_default();
            pool.try_pay_for(cost, &payment, &|restriction| {
                is_colorless_eldrazi
                    && matches!(restriction, ManaRestriction::EldraziSpellOrAbility)
            })
            .map_err(|error| illegal(&error.to_string()))
        }
        AbilityCost::SacrificeSelf => {
            let card = state
                .objects
                .get(&source_id)
                .ok_or_else(|| illegal(SOURCE_NOT_ON_BATTLEFIELD))?;
            (state.battlefield.contains(&source_id) && card.controller() == player_id)
                .then_some(())
                .ok_or_else(|| illegal(SOURCE_NOT_ON_BATTLEFIELD))
        }
        AbilityCost::Sacrifice { count, filters } => {
            let cost = AbilityCost::Sacrifice {
                count: *count,
                filters: filters.clone(),
            };
            let available = cost_choices(state, player_id, &cost, &[])?.len() as u32;
            (available >= *count)
                .then_some(())
                .ok_or_else(|| illegal(NOT_ENOUGH_OBJECTS))
        }
        AbilityCost::ExileSelf => state
            .find_zone(source_id)
            .map(|_| ())
            .ok_or_else(|| illegal(NO_ABILITY_HERE)),
        AbilityCost::PayLife(amount) => state
            .can_pay_life(player_id, *amount)
            .then_some(())
            .ok_or_else(|| illegal(super::legality::NOT_ENOUGH_LIFE)),
        AbilityCost::Discard(count) => {
            let in_hand = state
                .player_zones
                .get(player_id)
                .map_or(0, |zones| zones.hand.len()) as u32;
            (in_hand >= *count)
                .then_some(())
                .ok_or_else(|| illegal(NOT_ENOUGH_OBJECTS))
        }
        AbilityCost::PayEnergy(amount) => state
            .get_player(player_id)
            .is_some_and(|player| player.energy >= *amount)
            .then_some(())
            .ok_or_else(|| illegal(NOT_ENOUGH_ENERGY)),
        AbilityCost::RemoveCounters { counter, count } => state
            .objects
            .get(&source_id)
            .is_some_and(|card| card.counter_count(counter) >= *count)
            .then_some(())
            .ok_or_else(|| illegal(NOT_ENOUGH_COUNTERS)),
        AbilityCost::Loyalty(change) => {
            if *change >= 0 {
                return Ok(());
            }
            state
                .objects
                .get(&source_id)
                .is_some_and(|card| card.total_loyalty() >= change.unsigned_abs())
                .then_some(())
                .ok_or_else(|| illegal(NO_LOYALTY_LEFT))
        }
        // CR 701.43c
        AbilityCost::ExertSelf => state
            .battlefield
            .contains(&source_id)
            .then_some(())
            .ok_or_else(|| illegal(SOURCE_NOT_ON_BATTLEFIELD)),
    }
}

/// Pays every cost. The caller has already chosen the objects for costs
/// that need a choice; `chosen` holds them by cost index.
fn pay_costs(
    state: &mut GameState,
    player_id: &str,
    source_id: ObjectId,
    costs: &[AbilityCost],
    chosen: &[Vec<ObjectId>],
    mana_payment: Option<&[SymbolPayment]>,
) -> Result<(), ActionError> {
    for cost in costs {
        check_cost_payable(state, player_id, source_id, cost)?;
    }

    let mut choice_index = 0;
    for cost in costs {
        match cost {
            AbilityCost::TapSelf => {
                if let Some(card) = state.objects.get_mut(&source_id) {
                    card.tapped = true;
                }
            }
            AbilityCost::Mana(cost) => pay_mana(state, player_id, source_id, cost, mana_payment)?,
            AbilityCost::SacrificeSelf => {
                state.send_to_graveyard(source_id);
            }
            AbilityCost::Sacrifice { .. } => {
                let objects = chosen.get(choice_index).cloned().unwrap_or_default();
                choice_index += 1;
                for object_id in objects {
                    state.send_to_graveyard(object_id);
                }
            }
            // CR 113.6m: the card moves from wherever it is to exile.
            AbilityCost::ExileSelf => state.move_object(source_id, ZoneType::Exile),
            AbilityCost::PayLife(amount) => {
                if !state.pay_life(player_id, *amount) {
                    return Err(illegal(super::legality::NOT_ENOUGH_LIFE));
                }
            }
            AbilityCost::Discard(_) => {
                let objects = chosen.get(choice_index).cloned().unwrap_or_default();
                choice_index += 1;
                for object_id in objects {
                    if state.is_in_hand(player_id, object_id) {
                        state.move_object(object_id, ZoneType::Graveyard);
                    }
                }
            }
            AbilityCost::PayEnergy(amount) => {
                if !state.pay_energy(player_id, *amount) {
                    return Err(illegal(NOT_ENOUGH_ENERGY));
                }
            }
            AbilityCost::RemoveCounters { counter, count } => {
                if let Some(card) = state.objects.get_mut(&source_id) {
                    card.remove_counters(counter, *count);
                }
            }
            AbilityCost::Loyalty(change) => {
                let Some(card) = state.objects.get_mut(&source_id) else {
                    return Err(illegal(NO_ABILITY_HERE));
                };
                if *change >= 0 {
                    card.add_counters(crate::game::counter::CounterType::Loyalty, *change as u32);
                } else {
                    card.remove_loyalty(change.unsigned_abs());
                }
            }
            AbilityCost::ExertSelf => {
                state.turn_trackers.exerted.insert(source_id);
            }
        }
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
    let is_colorless_eldrazi = state.objects.get(&source_id).is_some_and(|card| {
        card.definition.colors.is_empty()
            && card
                .definition
                .subtypes
                .iter()
                .any(|subtype| subtype == "Eldrazi")
    });
    let payment = payment
        .map(<[SymbolPayment]>::to_vec)
        .or_else(|| only_payment(cost))
        .ok_or_else(|| illegal(MANA_PAYMENT_REQUIRED))?;
    let player = state
        .get_player_mut(player_id)
        .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?;
    player
        .mana_pool
        .try_pay_for(cost, &payment, &|restriction| {
            is_colorless_eldrazi && matches!(restriction, ManaRestriction::EldraziSpellOrAbility)
        })
        .map_err(|error| illegal(&error.to_string()))
}

/// The mana a mana ability adds when it resolves now.
pub(crate) fn mana_produced(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    effect: &AbilityEffect,
) -> Vec<ManaProduction> {
    match effect {
        AbilityEffect::AddMana(produced) => produced.clone(),
        AbilityEffect::AddManaConditional {
            base,
            bonus,
            condition,
        } => {
            let applies = condition.as_ref().is_none_or(|condition| {
                if *condition == crate::game::effect::Condition::SourceHasImprint {
                    source_has_imprint(state, source_id)
                } else {
                    condition_holds(state, condition, player_id).unwrap_or(false)
                }
            });
            if applies {
                base.iter().chain(bonus).cloned().collect()
            } else {
                base.clone()
            }
        }
        AbilityEffect::Effect(_) => vec![],
    }
}

fn source_has_imprint(state: &GameState, source_id: ObjectId) -> bool {
    state.objects.get(&source_id).is_some_and(|card| {
        card.counters.iter().any(|entry| {
            matches!(&entry.counter_type, crate::game::counter::CounterType::Named(name) if name.starts_with(crate::game::ability::IMPRINT_COUNTER_PREFIX))
        })
    })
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

/// CR 601.2c: the target kinds an ability needs.
pub(crate) fn target_kinds(effect: &AbilityEffect) -> Vec<Vec<TargetKind>> {
    match effect {
        AbilityEffect::Effect(effect) => crate::game::effect::target_requirements(effect),
        AbilityEffect::AddMana(_) | AbilityEffect::AddManaConditional { .. } => vec![],
    }
}

/// The abilities of a card that function from `zone`, including the
/// intrinsic mana abilities of land types.
pub(crate) fn abilities_in(definition: &CardDefinition, zone: ZoneType) -> Vec<ActivatedAbility> {
    all_activated(definition, zone)
}

/// The player whose object this is: the controller on the battlefield, the
/// owner anywhere else.
pub(crate) fn ability_controller(state: &GameState, source_id: ObjectId) -> Option<PlayerId> {
    let card = state.objects.get(&source_id)?;
    Some(if state.battlefield.contains(&source_id) {
        card.controller().clone()
    } else {
        card.owner.clone()
    })
}
/// Public wrapper used by the legal action builder.
pub(crate) fn check_activation_public(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    ability: &ActivatedAbility,
) -> Result<(), ActionError> {
    check_activation(state, player_id, source_id, ability)
}
