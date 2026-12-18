use crate::game::ability::{
    costs_text, AbilityCost, AbilityEffect, ActivatedAbility, Activation, IMPRINT_COUNTER_PREFIX,
};
use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{bind_x, bind_x_in_kinds, ExtendedFilter};
use crate::game::effect::{target_requirements, Condition, Effect, Filter, TargetKind, Value};
use crate::game::mana::{ManaProduction, ManaRestriction, ManaSymbol, SymbolPayment};
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::ability_cost::{
    can_pay_costs, check_mana_payment, cost_choices, pay_costs, NOT_ENOUGH_OBJECTS,
};
use super::effect_label::{ability_effect_label, effect_label};
use super::legality::{
    check_activation_condition, check_priority_action, check_sorcery_speed, check_target_count,
    fewest_ability_targets, illegal, validate_player, NOT_YOUR_PERMANENT,
};
use super::resolve::resolve_without_stack;
use super::selector::condition_holds;
use super::{check_state_and_triggers, ActionError};

const NO_ABILITY_HERE: &str = "no such ability on this object";
pub(crate) const NOT_AN_ACTIVATED_ABILITY: &str = "ability is not an activated ability";
pub(crate) const MANA_ABILITY_ACTION: &str = "use the mana ability action for this ability";
const NO_SUCH_CHOICE: &str = "the chosen object cannot pay this cost";
pub(crate) const LOYALTY_ALREADY_ACTIVATED: &str =
    "a loyalty ability of this permanent was already activated this turn";
const ADD_MANA: &str = "Add mana";
const SACRIFICE_CREATURE_PROMPT: &str = "Choose a creature to sacrifice";
const SACRIFICE_PROMPT: &str = "Choose a permanent to sacrifice";
const DISCARD_PROMPT: &str = "Choose a card to discard";
const EXILE_FROM_HAND_PROMPT: &str = "Choose a card in your hand to exile";
const EXILE_FROM_GRAVEYARD_PROMPT: &str = "Choose a card in your graveyard to exile";
const TAP_CREATURE_PROMPT: &str = "Choose another creature you control to tap";
const RETURN_ATTACKER_PROMPT: &str = "Choose an unblocked attacker to return to its owner's hand";
const RETURN_LAND_PROMPT: &str = "Choose a land you control to return to its owner's hand";
const OTHER_COST_PROMPT: &str = "Choose what pays this cost";
const NO_X: u32 = 0;
const ANY_X: u32 = u32::MAX;
const CREATURE_TYPE: &str = "creature";
#[cfg(test)]
pub(crate) use super::legality::VARIABLE_TARGET_COUNT;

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
    let x = paid_x(&ability.costs, activation.mana_payment.as_deref());
    check_ability_targets(
        state,
        player_id,
        source_id,
        &ability,
        x,
        &activation.targets,
    )?;
    can_pay_costs(state, player_id, source_id, &ability.costs)?;
    check_mana_payment(
        state,
        player_id,
        source_id,
        &ability.costs,
        activation.mana_payment.as_deref(),
    )?;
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
        let legal = cost_choices(state, &player_id, activation.source_id, cost, &already);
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
                source_stay: None,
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
            prompt: cost_choice_prompt(cost),
            continuation,
        });
        return Ok(());
    }

    finish_activation(state, &player_id, activation)
}

fn cost_choice_prompt(cost: &AbilityCost) -> String {
    let is_creature = |filter: &Filter| match filter {
        Filter::HasType(name) => name.eq_ignore_ascii_case(CREATURE_TYPE),
        Filter::Extended(ExtendedFilter::CardType(CardType::Creature)) => true,
        _ => false,
    };
    let prompt = match cost {
        AbilityCost::Sacrifice { filters, .. } if filters.iter().any(is_creature) => {
            SACRIFICE_CREATURE_PROMPT
        }
        AbilityCost::Sacrifice { .. } => SACRIFICE_PROMPT,
        AbilityCost::Discard(_) => DISCARD_PROMPT,
        AbilityCost::ExileFromHand(_) => EXILE_FROM_HAND_PROMPT,
        AbilityCost::ExileFromGraveyard { .. } => EXILE_FROM_GRAVEYARD_PROMPT,
        AbilityCost::TapAnotherCreature => TAP_CREATURE_PROMPT,
        AbilityCost::ReturnUnblockedAttacker => RETURN_ATTACKER_PROMPT,
        AbilityCost::ReturnLandToHand => RETURN_LAND_PROMPT,
        _ => return format!("{OTHER_COST_PROMPT}: {}", cost.text()),
    };
    prompt.to_string()
}

/// The cost index, choice index and remaining count of the next cost that
/// still needs objects chosen for it.
fn next_choice(costs: &[AbilityCost], chosen: &[Vec<ObjectId>]) -> Option<(usize, usize, u32)> {
    let mut choice_index = 0;
    for (index, cost) in costs.iter().enumerate() {
        let count = match cost {
            AbilityCost::Sacrifice { count, .. }
            | AbilityCost::ExileFromGraveyard { count, .. }
            | AbilityCost::Discard(count)
            | AbilityCost::ExileFromHand(count) => *count,
            AbilityCost::TapAnotherCreature
            | AbilityCost::ReturnUnblockedAttacker
            | AbilityCost::ReturnLandToHand => 1,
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

    let mut effect = match &ability.effect {
        AbilityEffect::Effect(effect) => (**effect).clone(),
        AbilityEffect::AddMana(_)
        | AbilityEffect::AddManaConditional { .. }
        | AbilityEffect::AddManaWithEffect { .. } => return Err(illegal(MANA_ABILITY_ACTION)),
    };

    // CR 113.7a: the source of the ability is the object that is there
    // before a cost moves it.
    let source_stay = state.zone_stay(activation.source_id);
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
        if let Some(timestamp) = zone_timestamp(state, activation.source_id) {
            state
                .turn_trackers
                .loyalty_activated_at
                .insert(activation.source_id, timestamp);
        }
    }

    let source_id = activation.source_id;
    let x = paid_x(&ability.costs, activation.mana_payment.as_deref());
    bind_x(&mut effect, x);
    // CR 116.1: a special action happens at once, and the player who took
    // it keeps priority (CR 116.3).
    if ability.special_action {
        let context = ResolutionContext {
            controller: player_id.to_string(),
            source_id,
            targets: vec![],
            x: 0,
            source_stay,
        };
        resolve_without_stack(state, &effect, &context)?;
        state.record_action();
        check_state_and_triggers(state);
        return Ok(());
    }
    let entry_id = state.push_to_stack(StackEntry {
        kind: StackEntryKind::Ability {
            source_id,
            effect: Box::new(effect),
            description: ability_description(&ability),
            triggered: false,
        },
        controller: player_id.to_string(),
        targets: activation.targets,
        target_epochs: vec![],
        mode_choices: vec![],
        x,
        id: 0,
        source_stay,
    });
    state.announce_targets(entry_id);
    // CR 117.3c: the activator receives priority and a new round starts.
    state.players_passed.clear();
    state.record_action();
    check_state_and_triggers(state);
    Ok(())
}

/// CR 107.3, 602.2b: the X of an activation is the amount of mana paid
/// for the {X} symbol of its cost. A cost with no {X} has an X of 0.
fn paid_x(costs: &[AbilityCost], mana_payment: Option<&[SymbolPayment]>) -> u32 {
    let Some(payment) = mana_payment else {
        return 0;
    };
    costs
        .iter()
        .find_map(|cost| match cost {
            AbilityCost::Mana(mana) => mana
                .symbols
                .iter()
                .position(|symbol| *symbol == ManaSymbol::X),
            _ => None,
        })
        .and_then(|index| payment.get(index))
        .map_or(0, |paid| {
            u32::try_from(paid.paid_with.len()).unwrap_or(u32::MAX)
        })
}

/// CR 602.2a: the activated ability `ability_index` of `source_id`, in the
/// zone it is in now. A permanent has the abilities that continuous effects
/// leave it (CR 613).
pub(crate) fn ability_at(
    state: &GameState,
    source_id: ObjectId,
    ability_index: usize,
) -> Result<(ZoneType, ActivatedAbility), ActionError> {
    let (zone, _) = state
        .find_zone(source_id)
        .ok_or_else(|| illegal(NO_ABILITY_HERE))?;
    let ability = state
        .effective_card(source_id)
        .ok_or_else(|| illegal(NO_ABILITY_HERE))?
        .activated_abilities(zone)
        .into_iter()
        .nth(ability_index)
        .ok_or_else(|| illegal(NOT_AN_ACTIVATED_ABILITY))?;
    Ok((zone, reduce_hand_ability(state, source_id, zone, ability)))
}

/// CR 602.2b, 601.2f: "This ability costs {1} less to activate for each
/// ..." lowers the generic mana of an ability that functions in the hand,
/// such as a channel ability.
fn reduce_hand_ability(
    state: &GameState,
    source_id: ObjectId,
    zone: ZoneType,
    mut ability: ActivatedAbility,
) -> ActivatedAbility {
    if zone != ZoneType::Hand {
        return ability;
    }
    let Some(card) = state.objects.get(&source_id) else {
        return ability;
    };
    let reduction = match &card.definition.casting.hand_ability_reduction {
        Some(Value::Constant(amount)) => *amount,
        Some(Value::Count(selector)) => state
            .select(selector, card.controller())
            .map_or(0, |matched| {
                u32::try_from(matched.len()).unwrap_or(u32::MAX)
            }),
        Some(Value::X | Value::Extended(_)) | None => 0,
    };
    let mut remaining = reduction;
    for cost in &mut ability.costs {
        let AbilityCost::Mana(mana) = cost else {
            continue;
        };
        for symbol in &mut mana.symbols {
            if let ManaSymbol::Generic(generic) = symbol {
                let reduced = remaining.min(*generic);
                *generic -= reduced;
                remaining -= reduced;
            }
        }
    }
    ability
}

/// CR 602.2: whether the player can start to activate the ability now. The
/// costs and the targets have separate checks.
pub(crate) fn check_activation(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    ability: &ActivatedAbility,
) -> Result<(), ActionError> {
    check_priority_action(state, player_id)?;
    let (zone, _) = state
        .find_zone(source_id)
        .ok_or_else(|| illegal(NO_ABILITY_HERE))?;
    let card = state
        .objects
        .get(&source_id)
        .ok_or_else(|| illegal(NO_ABILITY_HERE))?;
    if zone == ZoneType::Battlefield {
        if card.controller() != player_id {
            return Err(illegal(NOT_YOUR_PERMANENT));
        }
    } else if card.owner != player_id {
        return Err(illegal(NOT_YOUR_PERMANENT));
    }
    if ability.is_mana_ability {
        return Err(illegal(MANA_ABILITY_ACTION));
    }
    // CR 702.170b: plot is a special action, not an activated ability, so
    // an effect that stops activated abilities does not stop it.
    if !ability.special_action {
        if let Some(reason) = state.activated_ability_prohibited(player_id, source_id, false) {
            return Err(illegal(reason));
        }
    }
    check_activation_condition(state, player_id, source_id, ability)?;
    // CR 606.3
    if ability.is_sorcery_speed() {
        check_sorcery_speed(state, player_id)?;
    }
    if ability.is_loyalty_ability() && loyalty_activated_this_turn(state, source_id) {
        return Err(illegal(LOYALTY_ALREADY_ACTIVATED));
    }
    Ok(())
}

fn zone_timestamp(state: &GameState, object_id: ObjectId) -> Option<u64> {
    state
        .objects
        .get(&object_id)
        .map(|card| card.zone_timestamp)
}

/// CR 400.7, 606.3: a planeswalker that changed zones is a new object, so
/// an activation by the object it was does not count.
fn loyalty_activated_this_turn(state: &GameState, source_id: ObjectId) -> bool {
    let activated_at = state.turn_trackers.loyalty_activated_at.get(&source_id);
    activated_at.is_some() && activated_at.copied() == zone_timestamp(state, source_id)
}

/// The effect of an activated ability has to have a legal target before it
/// can go on the stack.
pub(crate) fn check_ability_targets(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    ability: &ActivatedAbility,
    x: u32,
    targets: &[SpellTarget],
) -> Result<(), ActionError> {
    let requirements = kinds_with_x(&ability.effect, x);
    let fewest = fewest_ability_targets(ability, requirements.len());
    check_target_count(
        state,
        player_id,
        Some(source_id),
        &requirements,
        fewest,
        targets,
    )
}

pub(crate) fn ability_description(ability: &ActivatedAbility) -> String {
    let effect = match &ability.effect {
        AbilityEffect::AddMana(_)
        | AbilityEffect::AddManaConditional { .. }
        | AbilityEffect::AddManaWithEffect { .. } => ADD_MANA.to_string(),
        AbilityEffect::Effect(effect) if ability.target_optional => ability_effect_label(effect),
        AbilityEffect::Effect(effect) => effect_label(effect),
    };
    format!("{}: {effect}", costs_text(&ability.costs))
}

/// The mana a mana ability adds when it resolves now, after the
/// replacement effects that change it (CR 106.12b).
pub(crate) fn mana_produced(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    effect: &AbilityEffect,
) -> Vec<ManaProduction> {
    let produced = with_chosen_type(
        state,
        source_id,
        printed_mana(state, player_id, source_id, effect),
    );
    state.replaced_mana(source_id, produced)
}

/// CR 106.6: mana that can be spent only on a creature spell of the chosen
/// type names the type chosen as its source entered.
fn with_chosen_type(
    state: &GameState,
    source_id: ObjectId,
    mut produced: Vec<ManaProduction>,
) -> Vec<ManaProduction> {
    let chosen = state.objects.get(&source_id).and_then(|source| {
        source
            .counters
            .iter()
            .find_map(|entry| entry.counter_type.chosen_creature_type().map(String::from))
    });
    for production in &mut produced {
        if let Some(ManaRestriction::CreatureOfChosenType { creature_type, .. }) =
            &mut production.restriction
        {
            if creature_type.is_none() {
                creature_type.clone_from(&chosen);
            }
        }
    }
    produced
}

fn printed_mana(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    effect: &AbilityEffect,
) -> Vec<ManaProduction> {
    match effect {
        AbilityEffect::AddMana(produced) | AbilityEffect::AddManaWithEffect { produced, .. } => {
            produced.clone()
        }
        AbilityEffect::AddManaConditional {
            base,
            bonus,
            condition,
        } => {
            let applies = condition.as_ref().is_none_or(|condition| {
                if *condition == Condition::SourceHasImprint {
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

/// CR 702.61: the imprinted card is linked to its source by a named counter.
fn source_has_imprint(state: &GameState, source_id: ObjectId) -> bool {
    state.objects.get(&source_id).is_some_and(|card| {
        card.counters.iter().any(|entry| {
            matches!(
                &entry.counter_type,
                CounterType::Named(name) if name.starts_with(IMPRINT_COUNTER_PREFIX)
            )
        })
    })
}

/// CR 601.2c: the target kinds an ability needs, as the legal actions list
/// them. The legal actions come before X is announced, so a target that
/// needs a larger X is listed too.
pub(crate) fn target_kinds(ability: &ActivatedAbility) -> Vec<Vec<TargetKind>> {
    let x = if has_x(&ability.costs) { ANY_X } else { NO_X };
    kinds_with_x(&ability.effect, x)
}

/// CR 601.2b, 601.2c, 602.2b: X is announced before the targets are
/// chosen, so a target is checked against it.
fn kinds_with_x(effect: &AbilityEffect, x: u32) -> Vec<Vec<TargetKind>> {
    let mut requirements = match effect {
        AbilityEffect::Effect(effect) => target_requirements(effect),
        AbilityEffect::AddMana(_)
        | AbilityEffect::AddManaConditional { .. }
        | AbilityEffect::AddManaWithEffect { .. } => vec![],
    };
    for kinds in &mut requirements {
        bind_x_in_kinds(kinds, x);
    }
    requirements
}

fn has_x(costs: &[AbilityCost]) -> bool {
    costs.iter().any(|cost| match cost {
        AbilityCost::Mana(mana) => mana.symbols.contains(&ManaSymbol::X),
        _ => false,
    })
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

#[cfg(test)]
mod tests_loyalty_new_object;
