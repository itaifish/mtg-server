use crate::engine::actions::legality::next_target_choices;
use crate::engine::actions::mana_payment::{can_pay_with_sources, pay_with_sources};
use crate::engine::actions::ActionError;
use crate::game::card::{CardInstance, ObjectId, PlayerId};
use crate::game::effect::esper::EsperEffect;
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect, ObjectRef};
use crate::game::effect::{target_requirements, Effect};
use crate::game::mana::ManaCost;
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::state::{
    AnswerContinuation, DecisionKind, GameState, PendingDecision, ResolutionCompletion,
    ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::refs::referenced_objects;
use super::{continuation, unhandled};

const COPY_TARGET_PROMPT: &str = "Choose the target of the copy";
/// The copy of a spell with one target keeps or changes that one target.
const ONE_TARGET: usize = 1;

/// Effects on spells and abilities on the stack.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        ExtendedEffect::CopySpell {
            spell,
            copies,
            targets,
            x,
        } => {
            let original = CopyOriginal {
                spell: *spell,
                targets,
                x: *x,
            };
            copy_spell(state, &original, *copies, context, work, completion);
        }
        ExtendedEffect::CounterUnlessPays { entry, cost } => {
            let entries = match entry {
                ObjectRef::Spec(spec) => referenced_objects(state, spec, context)?,
                ObjectRef::Bound(entry_id) => vec![*entry_id],
                ObjectRef::EventObject => vec![],
            };
            for entry_id in entries {
                counter_unless_paid(
                    state,
                    entry_id,
                    cost,
                    ZoneType::Graveyard,
                    context,
                    work,
                    completion,
                );
                if state.pending_decision.is_some() {
                    break;
                }
            }
        }
        ExtendedEffect::PayOrCounter {
            player,
            cost,
            entry,
        } => {
            if pay_with_sources(state, player, cost).is_err() {
                state.counter_stack_entry(*entry);
            }
        }
        _ => return Err(unhandled(effect)),
    }
    Ok(())
}

/// CR 118.12a: the controller of the spell or ability chooses whether to
/// pay. A player who can't pay isn't asked. CR 614.1a: a spell that is
/// countered goes to `countered_to`.
pub(super) fn counter_unless_paid(
    state: &mut GameState,
    entry_id: ObjectId,
    cost: &ManaCost,
    countered_to: ZoneType,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let Some(payer) = state
        .stack
        .entry(entry_id)
        .map(|entry| entry.controller.clone())
    else {
        return;
    };
    if !can_pay_with_sources(state, &payer, cost) {
        state.counter_stack_entry_to(entry_id, countered_to);
        return;
    }
    let (pay, counter) = payment_steps(&payer, cost, entry_id, countered_to);
    let answer = AnswerContinuation::YesNo {
        yes: vec![pay],
        no: vec![counter],
    };
    let name = state.stack_entry_name(entry_id);
    state.pending_decision = Some(PendingDecision {
        player_id: payer,
        kind: DecisionKind::YesNo,
        prompt: format!("Pay {cost}, or {name} is countered?"),
        continuation: continuation(context, work, completion, answer),
    });
}

/// CR 118.12a: the effect that pays `cost` and the effect that counters
/// `entry_id`.
fn payment_steps(
    payer: &PlayerId,
    cost: &ManaCost,
    entry_id: ObjectId,
    countered_to: ZoneType,
) -> (Effect, Effect) {
    let spell = ObjectRef::Bound(entry_id);
    if countered_to == ZoneType::Exile {
        let pay = EsperEffect::PayOrExile {
            player: payer.clone(),
            cost: cost.clone(),
            entry: entry_id,
        };
        let counter = ExtendedEffect::CounterSpellExiling { spell };
        (pay.into(), counter.into())
    } else {
        let pay = ExtendedEffect::PayOrCounter {
            player: payer.clone(),
            cost: cost.clone(),
            entry: entry_id,
        };
        let counter = ExtendedEffect::CounterSpell { spell };
        (pay.into(), counter.into())
    }
}

/// The spell a copy is made from, as it was cast.
struct CopyOriginal<'a> {
    spell: ObjectId,
    targets: &'a [SpellTarget],
    x: u32,
}

/// CR 707.10: puts one copy of the spell on the stack, then the rest. A
/// copy of a spell with one target asks whether to change it (CR 707.10c).
fn copy_spell(
    state: &mut GameState,
    original: &CopyOriginal,
    copies: u32,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    if copies == 0 {
        return;
    }
    let Some(copy_id) = put_copy_on_stack(state, original, &context.controller) else {
        return;
    };
    work.push(
        ExtendedEffect::CopySpell {
            spell: original.spell,
            copies: copies - 1,
            targets: original.targets.to_vec(),
            x: original.x,
        }
        .into(),
    );
    let Some(card) = state.objects.get(&copy_id) else {
        return;
    };
    let requirements = card
        .definition
        .spell_effect
        .as_ref()
        .map(target_requirements)
        .unwrap_or_default();
    let current = state
        .stack
        .entry(copy_id)
        .map(|entry| entry.targets.clone())
        .unwrap_or_default();
    let ([_], [kept]) = (requirements.as_slice(), current.as_slice()) else {
        state.announce_targets(copy_id);
        return;
    };
    let copier = (context.controller.as_str(), Some(copy_id));
    let mut legal = next_target_choices(state, copier, &requirements, &[]);
    if !legal.contains(kept) {
        legal.push(kept.clone());
    }
    let answer = AnswerContinuation::Extended(ExtendedAnswer::CopyTargets { copy_id });
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: u32::try_from(ONE_TARGET).unwrap_or(u32::MAX),
            max: u32::try_from(ONE_TARGET).unwrap_or(u32::MAX),
            legal,
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: COPY_TARGET_PROMPT.into(),
        continuation: continuation(context, work, completion, answer),
    });
}

/// CR 707.10: a copy has the characteristics, targets and X of the spell,
/// and is owned and controlled by `controller`.
fn put_copy_on_stack(
    state: &mut GameState,
    original: &CopyOriginal,
    controller: &PlayerId,
) -> Option<ObjectId> {
    let definition = state.objects.get(&original.spell)?.definition.clone();
    let original_epochs = state
        .stack
        .entry(original.spell)
        .map(|entry| entry.target_epochs.clone());
    let copy_id = state.new_object_id();
    let mut copy = CardInstance::new(copy_id, controller.clone(), definition);
    copy.is_copy = true;
    copy.zone_timestamp = state.continuous_effects.take_timestamp();
    state.objects.insert(copy_id, copy);
    let targets = original.targets.to_vec();
    let copy_id = state.push_to_stack(StackEntry::spell(
        copy_id,
        controller.clone(),
        targets,
        original.x,
    ));
    if let (Some(entry), Some(epochs)) = (state.stack.entry_mut(copy_id), original_epochs) {
        entry.target_epochs = epochs;
    }
    Some(copy_id)
}

/// CR 702.153a: casualty's copy. It is not legendary and has the
/// starting loyalty the casualty text gives it. It becomes a token as it
/// resolves (CR 707.10d).
pub(super) fn casualty_copy_on_stack(
    state: &mut GameState,
    spell: ObjectId,
    controller: &PlayerId,
    targets: &[SpellTarget],
    x: u32,
    power: u32,
) -> Option<ObjectId> {
    let mut definition = state.objects.get(&spell)?.definition.clone();
    let original_epochs = state
        .stack
        .entry(spell)
        .map(|entry| entry.target_epochs.clone());
    definition
        .supertypes
        .retain(|supertype| *supertype != crate::game::card::Supertype::Legendary);
    definition.loyalty = Some(power);
    let copy_id = state.new_object_id();
    let mut copy = CardInstance::new(copy_id, controller.clone(), definition);
    copy.is_copy = true;
    copy.zone_timestamp = state.continuous_effects.take_timestamp();
    state.objects.insert(copy_id, copy);
    let copy_id = state.push_to_stack(StackEntry::spell(
        copy_id,
        controller.clone(),
        targets.to_vec(),
        x,
    ));
    if let (Some(entry), Some(epochs)) = (state.stack.entry_mut(copy_id), original_epochs) {
        entry.target_epochs = epochs;
    }
    Some(copy_id)
}

/// The targets the copy gets in place of the original ones.
pub(crate) fn set_copy_targets(
    state: &mut GameState,
    copy_id: ObjectId,
    targets: Vec<SpellTarget>,
) {
    let epochs = state.target_epochs(&targets);
    if let Some(entry) = state.stack.entry_mut(copy_id) {
        entry.target_epochs = epochs;
        entry.targets = targets;
    }
    state.announce_targets(copy_id);
}

#[cfg(test)]
#[path = "stack_objects/tests_review8_copy_epochs.rs"]
mod tests_review8_copy_epochs;
