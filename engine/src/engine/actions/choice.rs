use crate::engine::state_based::{answer_cleanup_discard, answer_legend_rule, check_new_step};
use crate::engine::triggers::{
    apply_trigger_modes, apply_trigger_order, is_target_decision, place_trigger_first,
    put_trigger_on_stack, NOT_A_MODAL_TRIGGER,
};
use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::effect::{target_requirements, Effect};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};
use crate::game::zone::ZoneType;

use super::ability_cost::pay_fixed_costs;
use super::combat::answer_damage_division;
use super::etb::put_on_battlefield;
use super::land::turn_modal_land_face_up;
use super::legality::{
    check_target_count, fewest_effect_targets, illegal, validate_player, ILLEGAL_TARGET,
};
use super::priority::process_auto_passes;
use super::resolve::resume_resolution;
use super::{check_state_and_triggers, ActionError};

pub(crate) const NO_PENDING_CHOICE: &str = "no pending choice";
pub(crate) const NOT_YOUR_CHOICE: &str = "not your choice to make";
pub(crate) const NOT_A_YES_NO_CHOICE: &str = "the pending choice is not a yes or no choice";
pub(crate) const NOT_A_TARGET_CHOICE: &str = "the pending choice is not a choice of targets";
const NOT_A_NUMBER_CHOICE: &str = "the pending choice is not a choice of a number";
pub(crate) const NOT_A_MODE_CHOICE: &str = "the pending choice is not a choice of modes";
const NOT_AN_ORDER_CHOICE: &str = "the pending choice is not a choice of an order";
const COUNT_OUT_OF_RANGE: &str = "the number of answers is outside the allowed range";
pub(crate) const ANSWER_NOT_LEGAL: &str = "the answer is not one of the legal choices";
const ANSWER_REPEATED: &str = "the same choice cannot be made twice";
const NOT_IN_HAND: &str = "the chosen card is not in the discarding player's hand";
const WRONG_CONTINUATION: &str = "the answer does not match the pending choice";

/// Answers the pending decision. The decision stays pending when the answer
/// is illegal.
pub fn resolve_choice(
    state: &mut GameState,
    player_id: &str,
    answer: impl Into<DecisionAnswer>,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let decision = pending_decision_of(state, player_id)?.clone();
    let answer = answer.into();
    validate_answer(&decision.kind, &answer)?;
    apply_answer(state, decision, answer)
}

/// CR 603.3d: the controller of a triggered ability chooses its targets as
/// the ability goes on the stack.
pub fn choose_trigger_targets(
    state: &mut GameState,
    player_id: &str,
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let decision = pending_decision_of(state, player_id)?;
    if !is_target_decision(decision) {
        return Err(illegal(NOT_A_TARGET_CHOICE));
    }
    resolve_choice(state, player_id, DecisionAnswer::Objects(targets))
}

fn pending_decision_of<'a>(
    state: &'a GameState,
    player_id: &str,
) -> Result<&'a PendingDecision, ActionError> {
    let decision = state
        .pending_decision
        .as_ref()
        .ok_or_else(|| illegal(NO_PENDING_CHOICE))?;
    if decision.player_id != player_id {
        return Err(illegal(NOT_YOUR_CHOICE));
    }
    Ok(decision)
}

fn validate_answer(kind: &DecisionKind, answer: &DecisionAnswer) -> Result<(), ActionError> {
    match (kind, answer) {
        (DecisionKind::YesNo, DecisionAnswer::YesNo(_)) => Ok(()),
        (DecisionKind::YesNo, _) => Err(illegal(NOT_A_YES_NO_CHOICE)),
        (
            DecisionKind::ChooseObjects {
                min,
                max,
                legal,
                allow_repeats,
                ..
            },
            DecisionAnswer::Objects(targets),
        ) => {
            check_count(*min, *max, targets.len())?;
            for target in targets {
                if !legal.contains(target) {
                    return Err(illegal(ILLEGAL_TARGET));
                }
            }
            if !allow_repeats && has_repeats(targets) {
                return Err(illegal(ANSWER_REPEATED));
            }
            Ok(())
        }
        (DecisionKind::ChooseObjects { .. }, _) => Err(illegal(NOT_A_TARGET_CHOICE)),
        (DecisionKind::ChooseNumber { min, max }, DecisionAnswer::Number(number)) => {
            if number < min || number > max {
                return Err(illegal(ANSWER_NOT_LEGAL));
            }
            Ok(())
        }
        (DecisionKind::ChooseNumber { .. }, _) => Err(illegal(NOT_A_NUMBER_CHOICE)),
        (DecisionKind::ChooseMode { min, max, options }, DecisionAnswer::Modes(indices)) => {
            check_count(*min, *max, indices.len())?;
            for index in indices {
                if *index as usize >= options.len() {
                    return Err(illegal(ANSWER_NOT_LEGAL));
                }
            }
            if has_repeats(indices) {
                return Err(illegal(ANSWER_REPEATED));
            }
            Ok(())
        }
        (DecisionKind::ChooseMode { .. }, _) => Err(illegal(NOT_A_MODE_CHOICE)),
        (DecisionKind::OrderObjects { objects }, DecisionAnswer::Order(order)) => {
            if order.len() != objects.len()
                || has_repeats(order)
                || order.iter().any(|id| !objects.contains(id))
            {
                return Err(illegal(ANSWER_NOT_LEGAL));
            }
            Ok(())
        }
        (DecisionKind::OrderObjects { .. }, _) => Err(illegal(NOT_AN_ORDER_CHOICE)),
    }
}

fn check_count(min: u32, max: u32, actual: usize) -> Result<(), ActionError> {
    let actual = u32::try_from(actual).unwrap_or(u32::MAX);
    if actual < min || actual > max {
        return Err(illegal(COUNT_OUT_OF_RANGE));
    }
    Ok(())
}

fn has_repeats<T: PartialEq>(items: &[T]) -> bool {
    items
        .iter()
        .enumerate()
        .any(|(index, item)| items[..index].contains(item))
}

fn apply_answer(
    state: &mut GameState,
    decision: PendingDecision,
    answer: DecisionAnswer,
) -> Result<(), ActionError> {
    let mut continuation = decision.continuation.clone();
    if continuation.context.controller.is_empty() {
        continuation.context.controller = decision.player_id.clone();
    }
    match (&continuation.answer, answer) {
        (
            AnswerContinuation::EnterBattlefield {
                object_id,
                tapped,
                costs,
                then,
                back_face_up,
            },
            DecisionAnswer::YesNo(yes),
        ) => {
            let entry = PendingEntry {
                object_id: *object_id,
                tapped: *tapped,
                costs,
                then: then.as_deref(),
                back_face_up: *back_face_up,
            };
            answer_enter_battlefield(state, &entry, yes, decision)
        }
        (
            AnswerContinuation::TriggerTargets { trigger_index },
            DecisionAnswer::Objects(targets),
        ) => answer_trigger_targets(state, &decision, *trigger_index, targets),
        (AnswerContinuation::TriggerModes { trigger_index }, DecisionAnswer::Modes(chosen)) => {
            apply_trigger_modes(state, *trigger_index, &chosen)
                .ok_or_else(|| illegal(NOT_A_MODAL_TRIGGER))?;
            state.pending_decision = None;
            finish_decision(state)
        }
        (AnswerContinuation::TriggerOrder, DecisionAnswer::Order(order)) => {
            state.pending_decision = None;
            apply_trigger_order(state, &decision.player_id, &order);
            finish_decision(state)
        }
        (AnswerContinuation::TriggerFirst { placed }, DecisionAnswer::Modes(chosen)) => {
            state.pending_decision = None;
            let option = chosen.first().map_or(0, |index| *index as usize);
            place_trigger_first(state, &decision.player_id, *placed, option);
            finish_decision(state)
        }
        (
            AnswerContinuation::Discard {
                player_id,
                count,
                remaining_players,
            },
            DecisionAnswer::Objects(targets),
        ) => {
            discard_chosen(state, player_id, &targets)?;
            let remaining_players = remaining_players.clone();
            advance_discards(state, *count, remaining_players, continuation, decision)
        }
        (AnswerContinuation::ChooseOptions { options }, DecisionAnswer::Modes(indices)) => {
            let chosen = indices
                .iter()
                .filter_map(|index| options.get(*index as usize).cloned())
                .collect();
            state.pending_decision = None;
            resume_with_effects(state, continuation, decision, chosen)
        }
        (AnswerContinuation::YesNo { yes, no }, DecisionAnswer::YesNo(answer)) => {
            let chosen = if answer { yes.clone() } else { no.clone() };
            state.pending_decision = None;
            resume_with_effects(state, continuation, decision, chosen)
        }
        (AnswerContinuation::CombatDamage { attacker }, answer) => {
            answer_damage_division(state, *attacker, answer)
        }
        (AnswerContinuation::LegendRule, answer) => answer_legend_rule(state, &decision, answer),
        (AnswerContinuation::CleanupDiscard, answer) => answer_cleanup_discard(state, answer),
        (AnswerContinuation::Extended(extended), answer) => {
            let extended = extended.clone();
            extended::apply(state, extended, answer, continuation, decision)
        }
        (AnswerContinuation::ZoneReplacement { change, options }, answer) => {
            let (change, options) = (change.clone(), options.clone());
            replacement::answer_zone_replacement(
                state,
                change,
                &options,
                &answer,
                continuation,
                decision,
            )
        }
        (AnswerContinuation::DamageReplacement { damage, options }, answer) => {
            let (damage, options) = (damage.clone(), options.clone());
            replacement::answer_damage_replacement(
                state,
                damage,
                &options,
                &answer,
                continuation,
                decision,
            )
        }
        (AnswerContinuation::Continue, _) => {
            state.pending_decision = None;
            resume_continuation(state, continuation, decision)
        }
        _ => Err(illegal(WRONG_CONTINUATION)),
    }
}

/// A permanent that waits on a decision to pay its costs as it enters.
struct PendingEntry<'a> {
    object_id: ObjectId,
    tapped: bool,
    costs: &'a [AbilityCost],
    then: Option<&'a Continuation>,
    back_face_up: bool,
}

fn answer_enter_battlefield(
    state: &mut GameState,
    entry: &PendingEntry,
    yes: bool,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let object_id = entry.object_id;
    if yes {
        pay_fixed_costs(state, &decision.player_id, object_id, entry.costs)?;
    }
    if entry.back_face_up {
        turn_modal_land_face_up(state, object_id);
    }
    let waiting = WaitingEntry {
        object_id,
        tapped: if yes { entry.tapped } else { true },
        then: entry.then.cloned(),
    };
    state.pending_decision = None;
    enter_after_choice(state, waiting, decision, |_| {})
}

/// A permanent that waited on a decision as it entered, with how it enters
/// and the work that resumes after it.
pub(super) struct WaitingEntry {
    pub object_id: ObjectId,
    pub tapped: bool,
    pub then: Option<Continuation>,
}

/// CR 614.12: the permanent enters once the decision is answered. `chosen`
/// records on the permanent what the decision chose.
pub(super) fn enter_after_choice(
    state: &mut GameState,
    entry: WaitingEntry,
    decision: PendingDecision,
    chosen: impl FnOnce(&mut GameState),
) -> Result<(), ActionError> {
    let object_id = entry.object_id;
    // CR 305.2: a land played as the special action counts once the
    // decision is answered. A land that an effect puts onto the battlefield
    // from the hand is not a land play.
    let is_land_play = state.land_play == Some(object_id);
    put_on_battlefield(state, object_id, entry.tapped);
    if state.battlefield.contains(&object_id) {
        chosen(state);
    }
    if is_land_play {
        state.land_play = None;
        state.lands_played_this_turn += 1;
    }
    match entry.then {
        Some(then) => resume_continuation(state, then, decision),
        None => finish_decision(state),
    }
}

fn answer_trigger_targets(
    state: &mut GameState,
    decision: &PendingDecision,
    trigger_index: usize,
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    let trigger = state
        .pending_triggers
        .get(trigger_index)
        .ok_or_else(|| illegal(NOT_A_TARGET_CHOICE))?;
    let requirements = target_requirements(&trigger.effect);
    // CR 603.3d: "up to N targets" can be put on the stack with fewer.
    let fewest = fewest_effect_targets(&trigger.effect, requirements.len());
    if !targets.is_empty() || !trigger.target_optional {
        check_target_count(
            state,
            &decision.player_id,
            Some(trigger.source_id),
            &requirements,
            fewest,
            &targets,
        )?;
    }

    state.pending_decision = None;
    put_trigger_on_stack(state, trigger_index, targets);
    finish_decision(state)
}

/// CR 701.8a: the chosen cards must be in the discarding player's hand.
fn discard_chosen(
    state: &mut GameState,
    player_id: &str,
    targets: &[SpellTarget],
) -> Result<(), ActionError> {
    let objects = object_targets(targets)?;
    for object_id in &objects {
        if !state.is_in_hand(player_id, *object_id) {
            return Err(illegal(NOT_IN_HAND));
        }
    }
    state.pending_decision = None;
    for object_id in objects {
        state.move_object(object_id, ZoneType::Graveyard);
    }
    Ok(())
}

/// Finishes a chain of discards. Players who have no more cards than the
/// count discard their hand without a decision.
fn advance_discards(
    state: &mut GameState,
    count: u32,
    mut remaining_players: Vec<String>,
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    while let Some((player_id, rest)) = remaining_players.split_first() {
        let hand: Vec<_> = state
            .player_zones
            .get(player_id)
            .map(|zones| zones.hand.iter().copied().collect())
            .unwrap_or_default();
        if hand.is_empty() {
            remaining_players = rest.to_vec();
            continue;
        }
        if hand.len() as u32 <= count {
            for object_id in hand {
                state.move_object(object_id, ZoneType::Graveyard);
            }
            remaining_players = rest.to_vec();
            continue;
        }

        let mut next = continuation.clone();
        next.answer = AnswerContinuation::Discard {
            player_id: player_id.clone(),
            count,
            remaining_players: rest.to_vec(),
        };
        state.pending_decision = Some(discard_decision(
            state,
            player_id,
            count,
            rest.to_vec(),
            next,
        ));
        return finish_decision(state);
    }
    resume_continuation(state, continuation, decision)
}

fn object_targets(targets: &[SpellTarget]) -> Result<Vec<ObjectId>, ActionError> {
    targets
        .iter()
        .map(|target| match target {
            SpellTarget::Object(object_id) => Ok(*object_id),
            SpellTarget::Player(_) => Err(illegal(NOT_A_TARGET_CHOICE)),
        })
        .collect()
}

fn resume_with_effects(
    state: &mut GameState,
    mut continuation: Continuation,
    decision: PendingDecision,
    effects: Vec<Effect>,
) -> Result<(), ActionError> {
    for effect in effects.into_iter().rev() {
        continuation.remaining.push(effect);
    }
    resume_continuation(state, continuation, decision)
}

fn resume_continuation(
    state: &mut GameState,
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let step = (state.turn_number, state.phase);
    match resume_resolution(state, continuation) {
        // CR 723.1d: an effect that ended the turn put the game in the
        // cleanup step, which gets the checks of a new step.
        Ok(()) if step != (state.turn_number, state.phase) => {
            state.record_action();
            check_new_step(state);
            process_auto_passes(state)
        }
        Ok(()) => finish_decision(state),
        Err(error) => {
            state.pending_decision = Some(decision);
            Err(error)
        }
    }
}

pub(crate) fn discard_decision(
    state: &GameState,
    player_id: impl Into<String>,
    count: u32,
    remaining_players: Vec<String>,
    continuation: Continuation,
) -> PendingDecision {
    let player_id = player_id.into();
    let legal = state
        .player_zones
        .get(&player_id)
        .map(|zones| {
            zones
                .hand
                .iter()
                .copied()
                .map(SpellTarget::Object)
                .collect()
        })
        .unwrap_or_default();
    let prompt = format!("Choose {count} card(s) to discard");
    PendingDecision {
        player_id: player_id.clone(),
        kind: DecisionKind::ChooseObjects {
            min: count,
            max: count,
            legal,
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt,
        continuation: Continuation {
            answer: AnswerContinuation::Discard {
                player_id,
                count,
                remaining_players,
            },
            ..continuation
        },
    }
}

/// The game goes on from where the decision stopped it.
fn finish_decision(state: &mut GameState) -> Result<(), ActionError> {
    state.record_action();
    check_state_and_triggers(state);
    process_auto_passes(state)
}
mod extended;
mod replacement;

#[cfg(test)]
mod tests;
