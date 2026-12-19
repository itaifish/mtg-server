use crate::engine::state_based::check_new_step;
use crate::game::casting::{bestow_target_requirements, AlternativeCostKind, CastWay};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{target_requirements, Effect};
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::{
    Continuation, GameState, GameStatus, ResolutionCompletion, ResolutionContext, ZoneMove,
};
use crate::game::zone::ZoneType;

use super::etb::enter_battlefield_resuming;
use super::legality::{illegal, is_legal_target_from, OBJECT_NOT_FOUND};
use super::ActionError;

mod amass;
mod attacking;
pub(super) mod basic_lands;
mod decision;
pub(super) mod deck;
mod entry;
mod extended;

pub(super) use extended::set_copy_targets;
mod flow;
mod imprint;
mod look;
mod objects;
mod player;
mod rebound;
mod refs;
mod search;
mod tokens;

#[cfg(test)]
#[path = "resolve/tests_review8_targets.rs"]
mod tests_review8_targets;
#[cfg(test)]
#[path = "resolve/tests_review9_bestow.rs"]
mod tests_review9_bestow;

const STACK_EMPTY: &str = "stack is empty";

/// CR 608
pub(super) fn resolve_top_of_stack(state: &mut GameState) -> Result<(), ActionError> {
    let entry = state.stack.pop().ok_or_else(|| illegal(STACK_EMPTY))?;
    // CR 608.2n, 608.3: a spell's card stays on the stack until the
    // resolution moves it to the graveyard or the battlefield. A choice
    // during the resolution, such as the modes of a mode-on-resolution spell
    // or the name Disruptor Flute asks for as it enters, waits with the card
    // still there.
    if matches!(entry.kind, StackEntryKind::Spell { .. }) {
        state.stack.push(entry.clone());
    }

    let context = ResolutionContext {
        controller: entry.controller.clone(),
        source_id: entry.source_id(),
        targets: vec![],
        x: entry.x,
        source_stay: entry.source_stay,
    };

    match &entry.kind {
        StackEntryKind::Spell { object_id } => {
            let card = state
                .objects
                .get(object_id)
                .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
            let is_permanent = card.definition.card_types.iter().any(|t| t.is_permanent());
            let printed_effect = card.definition.spell_effect.clone();
            let cast_record = state.cast_record(*object_id).cloned();
            let is_bestow = cast_record.as_ref().is_some_and(|record| {
                record.way != CastWay::Normal
                    && record.alternative == Some(AlternativeCostKind::Bestow)
            });
            if is_bestow || is_permanent {
                state.log_resolved(*object_id);
            }
            if is_bestow {
                let target = entry.targets.first().cloned();
                let epoch = entry.target_epochs.first().copied().flatten();
                let legal_target = target
                    .as_ref()
                    .and_then(|target| {
                        let kinds = bestow_target_requirements().remove(0);
                        (target_is_same_object(state, target, epoch)
                            && is_legal_target_from(
                                state,
                                &entry.controller,
                                Some(entry.source_id()),
                                &kinds,
                                target,
                            ))
                        .then(|| target.clone())
                    })
                    .and_then(|target| match target {
                        SpellTarget::Object(object_id) => Some(object_id),
                        SpellTarget::Player(_) => None,
                    });
                // CR 702.103e: with no legal creature to enchant, the
                // spell resolves as an enchantment creature. CR 400.7: a
                // target that left the battlefield and came back is a new
                // object, so it is no legal target.
                match legal_target {
                    Some(target) => state.enter_bestowed(*object_id, target),
                    None => {
                        let resume =
                            Continuation::effects(context, vec![], ResolutionCompletion::Nothing);
                        enter_battlefield_resuming(state, *object_id, Some(resume))?;
                    }
                }
                return Ok(());
            }
            // CR 601.2b, 601.2c: a spell that was cast resolves with the
            // modes and the X it was cast with.
            let spell_effect = state
                .cast_record(*object_id)
                .and_then(|record| record.effect.clone())
                .or(printed_effect);

            // CR 608.3
            if is_permanent {
                // CR 707.10d: a copy of a permanent spell becomes a token
                // as it resolves.
                if state
                    .objects
                    .get(object_id)
                    .is_some_and(|card| card.is_copy)
                {
                    crate::engine::actions::etb::become_token_copy(state, *object_id);
                }
                let resume = Continuation::effects(context, vec![], ResolutionCompletion::Nothing);
                enter_battlefield_resuming(state, *object_id, Some(resume))?;
                return Ok(());
            }

            let mut context = context;
            let mut work = vec![];
            // CR 608.2b: a spell whose targets are all illegal does not
            // resolve, so rebound does not exile it.
            let mut completion = ResolutionCompletion::SendToGraveyard(*object_id);
            match spell_effect.map(|effect| (resolution_targets(state, &entry, &effect), effect)) {
                Some((Some(targets), effect)) => {
                    state.log_resolved(*object_id);
                    context.targets = targets;
                    work.push(effect);
                    if state.rebounds(*object_id) {
                        completion = ResolutionCompletion::Rebound(*object_id);
                    }
                }
                Some((None, _)) => state.log_did_not_resolve(*object_id),
                None => state.log_resolved(*object_id),
            }
            run_work(state, &context, &mut work, &completion)
        }
        StackEntryKind::Ability {
            effect, triggered, ..
        } => {
            let mut context = context;
            let mut work = vec![];
            let targets = resolution_targets(state, &entry, effect);
            match (*triggered, targets.is_some()) {
                (true, true) => state.log_ability_resolved(entry.source_id()),
                (true, false) => state.log_ability_did_not_resolve(entry.source_id()),
                (false, _) => {}
            }
            if let Some(targets) = targets {
                context.targets = targets;
                work.push(effect.as_ref().clone());
            }
            run_work(state, &context, &mut work, &ResolutionCompletion::Nothing)
        }
    }
}

/// CR 608.2b: a spell or ability whose targets are all illegal does not
/// resolve. Otherwise a target that is no longer legal is `None` while the
/// rest of the effect still applies.
fn resolution_targets(
    state: &GameState,
    entry: &StackEntry,
    effect: &Effect,
) -> Option<Vec<Option<SpellTarget>>> {
    let requirements = target_requirements(effect);
    let targets: Vec<Option<SpellTarget>> = entry
        .targets
        .iter()
        .enumerate()
        .map(|(index, target)| {
            let kinds = requirements.get(index)?;
            let epoch = entry.target_epochs.get(index).copied().flatten();
            (target_is_same_object(state, target, epoch)
                && is_legal_target_from(
                    state,
                    &entry.controller,
                    Some(entry.source_id()),
                    kinds,
                    target,
                ))
            .then(|| target.clone())
        })
        .collect();

    let all_targets_illegal = !targets.is_empty() && targets.iter().all(Option::is_none);
    (!all_targets_illegal).then_some(targets)
}

/// CR 400.7: an object that changed zones is a new object. An empty
/// `epoch` is a target saved before epochs were recorded, or a player.
fn target_is_same_object(state: &GameState, target: &SpellTarget, epoch: Option<u64>) -> bool {
    match (target, epoch) {
        (_, None) => true,
        (SpellTarget::Object(object_id), Some(timestamp)) => state
            .objects
            .get(object_id)
            .is_some_and(|card| card.zone_timestamp == timestamp),
        (SpellTarget::Player(_), Some(_)) => false,
    }
}

/// CR 605.3b: resolves the effect of a mana ability, which does not use
/// the stack.
pub(super) fn resolve_without_stack(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    run_work(
        state,
        context,
        &mut vec![effect.clone()],
        &ResolutionCompletion::Nothing,
    )
}

/// Resumes a resolution saved in a continuation. `remaining` is a stack, so
/// the last effect resolves next.
pub(super) fn resume_resolution(
    state: &mut GameState,
    continuation: Continuation,
) -> Result<(), ActionError> {
    let Continuation {
        context,
        mut remaining,
        completion,
        ..
    } = continuation;
    run_work(state, &context, &mut remaining, &completion)
}

fn run_work(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let mut context = context.clone();
    while state.pending_decision.is_none() {
        // CR 104.1, 723.1c: the check of an effect that ends the turn can
        // end the game, and the effects after it are not applied.
        if state.status == GameStatus::Finished {
            return Ok(());
        }
        // CR 616.1: the resolution waits while a player chooses how a zone
        // change or the damage of the last effect is replaced.
        let waiting = || Continuation::effects(context.clone(), work.clone(), completion.clone());
        if state.ask_zone_change_choice(waiting) || state.ask_damage_choice(waiting) {
            return Ok(());
        }
        let Some(effect) = work.pop() else {
            complete_resolution(state, &context, completion);
            return Ok(());
        };
        if switch_controller(&effect, &mut context, work) {
            continue;
        }
        // CR 113.7a: the effect deals damage with the source as it was when
        // the spell or ability went on the stack.
        let outer = state.resolving_source;
        state.resolving_source = context.source_stay.map(|stay| (context.source_id, stay));
        let resolved = resolve_effect(state, &effect, &context, work, completion);
        state.resolving_source = outer;
        if let Err(error) = resolved {
            // CR 603.6a: the work that finishes an open group ends with
            // this resolution, so the permanents already there get the
            // events of their entry now.
            state.finish_simultaneous_entry();
            return Err(error);
        }
    }
    Ok(())
}

/// "Its controller may ...": the effects that follow resolve with another
/// player as "you", and then the first controller takes the resolution
/// back. Returns whether `effect` was such a switch.
fn switch_controller(
    effect: &Effect,
    context: &mut ResolutionContext,
    work: &mut Vec<Effect>,
) -> bool {
    let Effect::Extended(extended) = effect else {
        return false;
    };
    let ExtendedEffect::Control(control) = extended.as_ref() else {
        return false;
    };
    match control {
        ControlEffect::AsPlayer { player, x, effect } => {
            work.push(
                ControlEffect::SetController {
                    player: context.controller.clone(),
                    x: context.x,
                }
                .into(),
            );
            work.push((**effect).clone());
            context.controller = player.clone();
            context.x = *x;
            true
        }
        ControlEffect::SetController { player, x } => {
            context.controller = player.clone();
            context.x = *x;
            true
        }
        _ => false,
    }
}

fn complete_resolution(
    state: &mut GameState,
    context: &ResolutionContext,
    completion: &ResolutionCompletion,
) {
    match completion {
        ResolutionCompletion::Nothing => {}
        // CR 608.2n: the spell goes to its owner's graveyard as the last
        // step of its resolution, if an effect has not moved it from the
        // stack already.
        ResolutionCompletion::SendToGraveyard(object_id) => {
            if state.stack.contains(object_id)
                && state.send_to_graveyard(*object_id) == ZoneMove::Waiting
            {
                // CR 616.1: the card stays on the stack until its
                // controller chooses. This runs again after the choice
                // and finds the card gone from the stack.
                state.ask_zone_change_choice(|| {
                    Continuation::effects(context.clone(), vec![], completion.clone())
                });
            }
        }
        ResolutionCompletion::Rebound(object_id) => {
            if !state.stack.contains(object_id) {
                return;
            }
            if state.move_object(*object_id, ZoneType::Exile) == ZoneMove::Waiting {
                state.ask_zone_change_choice(|| {
                    Continuation::effects(context.clone(), vec![], completion.clone())
                });
                return;
            }
            rebound::schedule(state, *object_id, &context.controller);
        }
        // CR 514.2, 514.3a: the discard is done, so the cleanup step
        // removes damage and ends, or gives priority if something
        // triggered.
        ResolutionCompletion::CleanupDiscard => {
            state.end_turn_effects();
            check_new_step(state);
        }
    }
}

fn resolve_effect(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        Effect::DealDamage { .. }
        | Effect::GainLife { .. }
        | Effect::LoseLife { .. }
        | Effect::DrawCards { .. }
        | Effect::Discard { .. }
        | Effect::Mill { .. }
        | Effect::AddMana { .. }
        | Effect::GainEnergy { .. } => player::resolve(state, effect, context, work, completion),
        Effect::Destroy { .. }
        | Effect::Exile { .. }
        | Effect::Bounce { .. }
        | Effect::Tap { .. }
        | Effect::Untap { .. }
        | Effect::AddCounters { .. }
        | Effect::RemoveCounters { .. }
        | Effect::Counter { .. }
        | Effect::SetTapped { .. }
        | Effect::ModifyPowerToughness { .. } => objects::resolve(state, effect, context),
        Effect::CreateToken {
            token,
            count,
            player,
        } => tokens::create_tokens(state, token, count, player, context, work, completion),
        Effect::CreateTokenAttacking { .. }
        | Effect::SetAttacking { .. }
        | Effect::AddAttacker { .. } => {
            attacking::resolve(state, effect, context, work, completion)
        }
        Effect::Amass { .. } | Effect::AmassChosen { .. } => {
            amass::resolve(state, effect, context, completion)
        }
        Effect::SearchLibrary { .. } | Effect::SearchStep(_) | Effect::SearchPlace { .. } => {
            search::resolve(state, effect, context, work, completion)
        }
        Effect::Scry { .. }
        | Effect::Surveil { .. }
        | Effect::LookStep(_)
        | Effect::FinishLook(_) => look::resolve(state, effect, context, work, completion),
        Effect::Imprint { .. }
        | Effect::ImprintChoose { .. }
        | Effect::ImprintChosen { .. }
        | Effect::ReturnImprinted => imprint::resolve(state, effect, context),
        Effect::Sequence(_)
        | Effect::Conditional { .. }
        | Effect::Choose { .. }
        | Effect::ActivateStep(_)
        | Effect::ActivateChosen { .. } => flow::resolve(state, effect, context, work, completion),
        Effect::Extended(effect) => extended::resolve(state, effect, context, work, completion),
        Effect::Described { .. } => Ok(()),
        // ForEach has no way to name the object of each pass.
        Effect::ForEach { .. } | Effect::Custom { .. } => Err(unimplemented(effect)),
    }
}

/// The error for an effect the engine cannot resolve yet.
fn unimplemented(effect: &Effect) -> ActionError {
    ActionError::Unimplemented(effect.name().into())
}

#[cfg(test)]
mod tests_sacrifice_effects;
#[cfg(test)]
mod tests_waiting_zone_change;
