use crate::engine::actions::cast::{advance_cast, CastProgress};
use crate::engine::actions::etb::enter_battlefield_under;
use crate::engine::actions::legality::legal_targets_from;
use crate::engine::actions::ActionError;
use crate::game::ability::EXILED_WITH_COUNTER_PREFIX;
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::continuous::{
    AffectedSelector, ContinuousEffect, Duration, Layer, Modification, RuleEffectKind,
};
use crate::game::counter::CounterType;
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::entry::EntryEffect;
use crate::game::effect::extended::{
    bind_x, ExtendedAnswer, ExtendedEffect, ObjectAction, ObjectEpoch,
};
use crate::game::effect::{target_requirements, Effect, LibraryFilter};
use crate::game::event::TriggerEvent;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::decision::{object_name, object_names};
use super::super::refs::referenced_objects;
use super::continuation;

pub(crate) const RETURN_AT_END_STEP: &str =
    "Return the exiled card to the battlefield under its owner's control.";
pub(crate) const SACRIFICE_AT_END_STEP: &str =
    "Sacrifice the returned creature at the beginning of the next end step.";
const REBOUND_TARGET_PROMPT: &str = "Choose a target for the spell";
const GRAVEYARD_PROMPT: &str = "You may return a card from your graveyard to your hand";
const LINKED_PROMPT: &str = "Choose a creature card exiled with this creature";
const NO_CARD: u32 = 0;
const ONE_CARD: u32 = 1;
const ONE_COUNTER: u32 = 1;
/// CR 107.3b: X is 0 for a spell cast without paying its mana cost.
const FREE_CAST_X: u32 = 0;

/// Effects of the blink decks.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &BlinkEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        BlinkEffect::Flicker { target } => {
            let exiled = exile_permanents(state, referenced_objects(state, target, context)?);
            work.push(return_together(exiled, None));
        }
        BlinkEffect::ExileUntilEndStep {
            target,
            reward_source,
        } => {
            let reward = reward_source
                .then(|| state.object_epoch(context.source_id))
                .flatten()
                .filter(|source| state.is_at_epoch(source));
            let exiled = exile_permanents(state, referenced_objects(state, target, context)?);
            if !exiled.is_empty() {
                state.continuous_effects.add_delayed_trigger(
                    context.source_id,
                    context.controller.clone(),
                    next_end_step(),
                    vec![],
                    return_together(exiled, reward),
                    RETURN_AT_END_STEP,
                );
            }
        }
        BlinkEffect::ReturnExiled { card, reward } => {
            if !state.is_exiled_at_epoch(card) {
                return Ok(());
            }
            let Some(owner) = state
                .objects
                .get(&card.object_id)
                .map(|exiled| exiled.owner.clone())
            else {
                return Ok(());
            };
            let entered_under_controller = owner == context.controller;
            let reward = reward.filter(|_| entered_under_controller);
            if let Some(reward) = reward {
                work.push(
                    BlinkEffect::RewardReturn {
                        card_id: card.object_id,
                        reward,
                    }
                    .into(),
                );
            }
            let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
            enter_battlefield_under(state, card.object_id, &owner, Some(resume))?;
            return Ok(());
        }
        BlinkEffect::RewardReturn { card_id, reward } => {
            let entered_under_controller = state.battlefield.contains(card_id)
                && state
                    .objects
                    .get(card_id)
                    .is_some_and(|card| *card.controller() == context.controller);
            if entered_under_controller && state.is_at_epoch(reward) {
                state.put_counters(
                    reward.object_id,
                    CounterType::plus_one_plus_one(),
                    ONE_COUNTER,
                );
            }
        }
        BlinkEffect::ReboundCast { card } => offer_rebound(state, card, context, work, completion),
        BlinkEffect::CastExiledFree {
            card_id,
            targets,
            mana_value_below,
        } => {
            let cast = FreeCast {
                card_id: *card_id,
                targets,
                mana_value_below: *mana_value_below,
            };
            cast_exiled_free(state, &cast, context, work, completion)?;
        }
        BlinkEffect::MayReturnFromGraveyard { any_of } => {
            may_return_from_graveyard(state, any_of, context, work, completion);
        }
        BlinkEffect::ExileLinked { target } => {
            for card_id in referenced_objects(state, target, context)? {
                exile_linked(state, card_id, context.source_id);
            }
        }
        BlinkEffect::Adapt { count } => {
            let has_none = state
                .objects
                .get(&context.source_id)
                .is_some_and(|card| card.counter_count(&CounterType::plus_one_plus_one()) == 0);
            if has_none {
                state.put_counters(context.source_id, CounterType::plus_one_plus_one(), *count);
            }
        }
        BlinkEffect::ReturnLinkedCreature => {
            return_linked_creature(state, context, work, completion);
        }
        BlinkEffect::ReturnLinkedChosen { card_id } => {
            if !state.exile.contains(card_id) {
                return Ok(());
            }
            if let Some(source) = state.objects.get_mut(&context.source_id) {
                source.remove_counters(&exiled_with_counter(*card_id), ONE_COUNTER);
            }
            work.push(BlinkEffect::BindReturnedCreature { card_id: *card_id }.into());
            let controller = context.controller.clone();
            return enter_under(state, *card_id, &controller, context, work, completion);
        }
        BlinkEffect::BindReturnedCreature { card_id } => {
            bind_returned_creature(state, *card_id, context);
        }
    }
    Ok(())
}

fn next_end_step() -> TriggerEvent {
    TriggerEvent::PhaseStarted {
        phase: Phase::Ending(EndingStep::End),
    }
}

fn exiled_with_counter(card_id: ObjectId) -> CounterType {
    CounterType::Named(format!("{EXILED_WITH_COUNTER_PREFIX}{card_id}"))
}

/// CR 603.6a: the cards return in one event, so each sees the others enter.
pub(super) fn return_together(cards: Vec<ObjectEpoch>, reward: Option<ObjectEpoch>) -> Effect {
    let effects = cards
        .into_iter()
        .map(|card| BlinkEffect::ReturnExiled { card, reward }.into())
        .collect();
    EntryEffect::Together { effects }.into()
}

/// Exiles the permanents and returns the cards that reached exile.
/// CR 111.8: a token that left the battlefield can't come back, so it is
/// not returned here.
fn exile_permanents(state: &mut GameState, objects: Vec<ObjectId>) -> Vec<ObjectEpoch> {
    let mut exiled = vec![];
    for object_id in objects {
        if !state.battlefield.contains(&object_id) {
            continue;
        }
        let is_token = state
            .objects
            .get(&object_id)
            .is_some_and(|card| card.is_token());
        state.move_object(object_id, ZoneType::Exile);
        if is_token || !state.exile.contains(&object_id) {
            continue;
        }
        exiled.extend(state.object_epoch(object_id));
    }
    exiled
}

/// CR 110.2a: puts the card onto the battlefield under `controller`'s
/// control. The work that follows waits when the permanent asks a
/// question as it enters.
fn enter_under(
    state: &mut GameState,
    object_id: ObjectId,
    controller: &str,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
    enter_battlefield_under(state, object_id, controller, Some(resume)).map(|_| ())
}

/// CR 702.88a: the controller may cast the card rebound exiled.
/// CR 307.5: a player who can cast spells only when they could cast a
/// sorcery can't cast one while an ability resolves.
fn offer_rebound(
    state: &mut GameState,
    card: &ObjectEpoch,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    if !state.is_exiled_at_epoch(card) || state.casts_only_as_sorcery(&context.controller) {
        return;
    }
    let name = object_name(state, card.object_id);
    let cast = BlinkEffect::CastExiledFree {
        card_id: card.object_id,
        targets: vec![],
        mana_value_below: None,
    };
    let answer = AnswerContinuation::YesNo {
        yes: vec![cast.into()],
        no: vec![],
    };
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::YesNo,
        prompt: format!("Cast {name} from exile without paying its mana cost?"),
        continuation: continuation(context, work, completion, answer),
    });
}

/// The exiled card cast without paying its mana cost.
struct FreeCast<'a> {
    card_id: ObjectId,
    targets: &'a [SpellTarget],
    mana_value_below: Option<u32>,
}

/// CR 601.2c: a spell with no modes gets its targets here, one decision
/// for each. CR 608.2g: the card is cast while the ability resolves. A
/// card that can't be cast stays in exile.
fn cast_exiled_free(
    state: &mut GameState,
    cast: &FreeCast,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let &FreeCast {
        card_id,
        targets,
        mana_value_below,
    } = cast;
    if !state.exile.contains(&card_id) {
        return Ok(());
    }
    let Some(definition) = state
        .objects
        .get(&card_id)
        .map(|card| card.definition.clone())
    else {
        return Ok(());
    };
    let controller = context.controller.clone();
    let is_modal = definition.casting.modes.is_some();
    let requirements = match (&definition.spell_effect, is_modal) {
        (Some(effect), false) => {
            let mut effect = effect.clone();
            bind_x(&mut effect, FREE_CAST_X);
            target_requirements(&effect)
        }
        _ => vec![],
    };
    if let Some(kinds) = requirements.get(targets.len()) {
        let legal: Vec<SpellTarget> = legal_targets_from(state, &controller, Some(card_id), kinds)
            .into_iter()
            .filter(|target| !targets.contains(target))
            .collect();
        if legal.is_empty() {
            return Ok(());
        }
        let answer = AnswerContinuation::Extended(ExtendedAnswer::FreeCastTarget {
            card_id,
            targets: targets.to_vec(),
            mana_value_below,
        });
        state.pending_decision = Some(PendingDecision {
            player_id: controller,
            kind: DecisionKind::ChooseObjects {
                min: ONE_CARD,
                max: ONE_CARD,
                legal,
                reveal_hidden: false,
                allow_repeats: false,
            },
            prompt: REBOUND_TARGET_PROMPT.into(),
            continuation: continuation(context, work, completion, answer),
        });
        return Ok(());
    }

    let Some(object) = state.object_epoch(card_id) else {
        return Ok(());
    };
    state.add_rule_effect(
        RuleEffectKind::MayCastFree {
            object,
            player: controller.clone(),
            mana_value_below,
        },
        Duration::UntilEndOfTurn,
    );
    let request = CastRequest {
        object_id: card_id,
        targets: (!is_modal).then(|| targets.to_vec()),
        asked: true,
        in_resolution: true,
        ..Default::default()
    };
    match advance_cast(state, &controller, request) {
        Ok(CastProgress::Cast) => Ok(()),
        // The rest of the resolution waits for the choices of the cast.
        Ok(CastProgress::AwaitsChoice) => {
            let resolution =
                Continuation::effects(context.clone(), work.to_vec(), completion.clone());
            if let Some(decision) = state.pending_decision.as_mut() {
                decision.continuation.carry(resolution);
            }
            Ok(())
        }
        Err(ActionError::Illegal(reason)) => {
            tracing::info!(player_id = controller, reason, "the card was not cast");
            state.revoke_free_cast(card_id);
            Ok(())
        }
        Err(error) => {
            state.revoke_free_cast(card_id);
            Err(error)
        }
    }
}

fn may_return_from_graveyard(
    state: &mut GameState,
    any_of: &[LibraryFilter],
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let legal: Vec<SpellTarget> = state
        .player_zones
        .get(&context.controller)
        .map(|zones| {
            zones
                .graveyard
                .iter()
                .filter(|card_id| {
                    state.objects.get(card_id).is_some_and(|card| {
                        any_of.iter().any(|filter| filter.matches(&card.definition))
                    })
                })
                .map(|card_id| SpellTarget::Object(*card_id))
                .collect()
        })
        .unwrap_or_default();
    if legal.is_empty() {
        return;
    }
    let answer = AnswerContinuation::Extended(ExtendedAnswer::MoveChosen {
        destination: ZoneType::Hand,
    });
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: NO_CARD,
            max: ONE_CARD,
            legal,
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: GRAVEYARD_PROMPT.into(),
        continuation: continuation(context, work, completion, answer),
    });
}

/// CR 607.2a: the card is exiled "with" the source while the source
/// stays the same object. The link is a named counter on the source.
fn exile_linked(state: &mut GameState, card_id: ObjectId, source_id: ObjectId) {
    if !matches!(state.find_zone(card_id), Some((ZoneType::Graveyard, _))) {
        return;
    }
    state.move_object(card_id, ZoneType::Exile);
    if !state.exile.contains(&card_id) || !state.battlefield.contains(&source_id) {
        return;
    }
    if let Some(source) = state.objects.get_mut(&source_id) {
        source.add_counters(exiled_with_counter(card_id), ONE_COUNTER);
    }
}

/// The creature cards exiled with the source that are still in exile.
fn linked_creature_cards(state: &GameState, source_id: ObjectId) -> Vec<ObjectId> {
    let Some(source) = state.objects.get(&source_id) else {
        return vec![];
    };
    source
        .counters
        .iter()
        .filter(|entry| entry.count > 0)
        .filter_map(|entry| match &entry.counter_type {
            CounterType::Named(name) => name
                .strip_prefix(EXILED_WITH_COUNTER_PREFIX)
                .and_then(|id| id.parse::<ObjectId>().ok()),
            _ => None,
        })
        .filter(|card_id| {
            state.exile.contains(card_id)
                && state
                    .objects
                    .get(card_id)
                    .is_some_and(|card| card.definition.card_types.contains(&CardType::Creature))
        })
        .collect()
}

fn return_linked_creature(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    if !state.battlefield.contains(&context.source_id) {
        return;
    }
    let cards = linked_creature_cards(state, context.source_id);
    let chosen = |card_id: ObjectId| Effect::from(BlinkEffect::ReturnLinkedChosen { card_id });
    match cards.as_slice() {
        [] => {}
        [card_id] => work.push(chosen(*card_id)),
        _ => {
            let answer = AnswerContinuation::ChooseOptions {
                options: cards.iter().copied().map(chosen).collect(),
            };
            state.pending_decision = Some(PendingDecision {
                player_id: context.controller.clone(),
                kind: DecisionKind::ChooseMode {
                    min: ONE_CARD,
                    max: ONE_CARD,
                    options: object_names(state, &cards),
                },
                prompt: LINKED_PROMPT.into(),
                continuation: continuation(context, work, completion, answer),
            });
        }
    }
}

/// CR 122.1h: the finality counter. "It gains haste" has no stated end
/// (CR 611.2a). CR 603.7: the sacrifice is a delayed triggered ability.
fn bind_returned_creature(state: &mut GameState, card_id: ObjectId, context: &ResolutionContext) {
    if !state.battlefield.contains(&card_id) {
        return;
    }
    if let Some(card) = state.objects.get_mut(&card_id) {
        card.add_counters(CounterType::Finality, ONE_COUNTER);
    }
    state.add_continuous_effect(ContinuousEffect::new(
        context.source_id,
        Layer::Ability,
        Duration::Indefinite,
        AffectedSelector::Object(card_id),
        Modification::AddKeyword(Keyword::Haste),
    ));
    let Some(object) = state.object_epoch(card_id) else {
        return;
    };
    state.continuous_effects.add_delayed_trigger(
        context.source_id,
        context.controller.clone(),
        next_end_step(),
        vec![],
        ExtendedEffect::OnObjects {
            objects: vec![object],
            action: ObjectAction::Sacrifice,
        }
        .into(),
        SACRIFICE_AT_END_STEP,
    );
}

#[cfg(test)]
#[path = "blink/tests_review8_phelia.rs"]
mod tests_review8_phelia;
