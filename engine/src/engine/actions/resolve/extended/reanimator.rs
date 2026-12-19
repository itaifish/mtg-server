use crate::engine::actions::etb::{enter_battlefield_under, Entry};
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::effect::allosaurus::AllosaurusEffect;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect, ObjectAction};
use crate::game::effect::reanimator::{ReanimatorEffect, CARD_TYPES_IN_ORDER, COUNTER_OPTION};
use crate::game::effect::{Effect, Filter, TargetSpec, Value};
use crate::game::event::{object_matches_filters, TriggerEvent};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::decision::object_names;
use super::super::refs::referenced_objects;
use super::continuation;

pub(crate) const EXILE_AT_END_STEP: &str =
    "Exile the returned creature at the beginning of the next end step.";
const MILLED_PROMPT: &str =
    "Choose a milled card to put into your hand, or put a +1/+1 counter on this creature";
const KEEP_PROMPT_PREFIX: &str = "You may put a revealed ";
const KEEP_PROMPT_SUFFIX: &str = " card into your hand";
const NO_CARD: u32 = 0;
const ONE: u32 = 1;

/// Effects of the reanimator deck.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ReanimatorEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        ReanimatorEffect::ReturnWithHasteUntilEndStep { target } => {
            return_with_haste(state, target, context, work, completion)?;
        }
        ReanimatorEffect::BindReturned { card_id } => bind_returned(state, *card_id, context),
        ReanimatorEffect::ReturnWithCounter { target, counter } => {
            return_with_counter(state, target, counter, context, work, completion)?;
        }
        ReanimatorEffect::MillMayTakeElseCounter { count, filters } => {
            mill_may_take(state, *count, filters, context, work, completion);
        }
        ReanimatorEffect::TakeMilled { card_id } => {
            if is_in_zone(state, *card_id, ZoneType::Graveyard) {
                state.move_object(*card_id, ZoneType::Hand);
            }
        }
        ReanimatorEffect::RevealKeepOneOfEachType { count } => {
            let revealed = top_of_library(state, &context.controller, *count);
            if !revealed.is_empty() {
                work.push(
                    ControlEffect::BottomInRandomOrder {
                        cards: revealed.clone(),
                    }
                    .into(),
                );
                keep_of_type(state, revealed, 0, context, work, completion);
            }
        }
        ReanimatorEffect::KeepOfType { revealed, stage } => {
            keep_of_type(state, revealed.clone(), *stage, context, work, completion);
        }
        ReanimatorEffect::ExileCopiedCard { card } => {
            let unchanged = is_in_zone(state, card.object_id, ZoneType::Graveyard)
                && state
                    .objects
                    .get(&card.object_id)
                    .is_some_and(|object| object.zone_timestamp == card.zone_timestamp);
            if unchanged {
                state.move_object(card.object_id, ZoneType::Exile);
            }
        }
    }
    Ok(())
}

fn is_in_zone(state: &GameState, object_id: ObjectId, zone: ZoneType) -> bool {
    state
        .find_zone(object_id)
        .is_some_and(|(found, _)| found == zone)
}

fn top_of_library(state: &GameState, player_id: &str, count: u32) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .library
                .iter()
                .rev()
                .take(usize::try_from(count).unwrap_or(usize::MAX))
                .copied()
                .collect()
        })
        .unwrap_or_default()
}

/// CR 608.2b: a target card that left the graveyard is not returned.
fn return_with_haste(
    state: &mut GameState,
    target: &TargetSpec,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let Some(card_id) = referenced_objects(state, target, context)?
        .into_iter()
        .find(|card| is_in_zone(state, *card, ZoneType::Graveyard))
    else {
        return Ok(());
    };
    work.push(ReanimatorEffect::BindReturned { card_id }.into());
    let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
    let controller = context.controller.clone();
    enter_battlefield_under(state, card_id, &controller, Some(resume)).map(|_| ())
}

/// CR 608.2b: a target card that left the graveyard is not returned.
/// CR 122.6a: the counter goes on right after the card enters, or once the choice
/// its entry asks for is answered.
fn return_with_counter(
    state: &mut GameState,
    target: &TargetSpec,
    counter: &CounterType,
    context: &ResolutionContext,
    work: &mut [Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let Some(object_id) = referenced_objects(state, target, context)?
        .into_iter()
        .find(|card| is_in_zone(state, *card, ZoneType::Graveyard))
    else {
        return Ok(());
    };
    let mut resumed = work.to_vec();
    resumed.push(
        AllosaurusEffect::CounterOnEntered {
            object_id,
            counter: counter.clone(),
        }
        .into(),
    );
    let resume = Continuation::effects(context.clone(), resumed, completion.clone());
    let controller = context.controller.clone();
    if enter_battlefield_under(state, object_id, &controller, Some(resume))? == Entry::Entered {
        state.put_counters_on_entered(object_id, counter.clone());
    }
    Ok(())
}

/// CR 400.7, 603.7c: the haste and the exile apply to the object that
/// entered, and not to a new object it becomes after a blink.
fn bind_returned(state: &mut GameState, card_id: ObjectId, context: &ResolutionContext) {
    if !state.battlefield.contains(&card_id) {
        return;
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
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![],
        ExtendedEffect::OnObjects {
            objects: vec![object],
            action: ObjectAction::Exile,
        }
        .into(),
        EXILE_AT_END_STEP,
    );
}

/// CR 701.17a: the cards milled are the ones that reached the graveyard.
fn mill_may_take(
    state: &mut GameState,
    count: u32,
    filters: &[Filter],
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let top = top_of_library(state, &context.controller, count);
    for card in &top {
        state.send_to_graveyard(*card);
    }
    let takeable: Vec<ObjectId> = top
        .into_iter()
        .filter(|card| is_in_zone(state, *card, ZoneType::Graveyard))
        .filter(|card| object_matches_filters(state, *card, filters))
        .collect();
    let counter = Effect::AddCounters {
        target: TargetSpec::Source,
        counter: CounterType::plus_one_plus_one(),
        count: Value::Constant(ONE),
    };
    let mut names = object_names(state, &takeable);
    names.push(COUNTER_OPTION.into());
    let mut options: Vec<Effect> = takeable
        .iter()
        .map(|card_id| ReanimatorEffect::TakeMilled { card_id: *card_id }.into())
        .collect();
    options.push(counter);
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: ONE,
            max: ONE,
            options: names,
        },
        prompt: MILLED_PROMPT.into(),
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::ChooseOptions { options },
        ),
    });
}

/// One decision for each card type that a revealed card still in the
/// library has. A card of two types counts for the first type it is
/// chosen for, and is no longer offered after that.
fn keep_of_type(
    state: &mut GameState,
    revealed: Vec<ObjectId>,
    first_stage: usize,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    for (stage, card_type) in CARD_TYPES_IN_ORDER.iter().enumerate().skip(first_stage) {
        let legal: Vec<SpellTarget> = revealed
            .iter()
            .copied()
            .filter(|card| is_in_zone(state, *card, ZoneType::Library))
            .filter(|card| {
                state
                    .objects
                    .get(card)
                    .is_some_and(|object| object.definition.card_types.contains(card_type))
            })
            .map(SpellTarget::Object)
            .collect();
        if legal.is_empty() {
            continue;
        }
        work.push(
            ReanimatorEffect::KeepOfType {
                revealed: revealed.clone(),
                stage: stage + 1,
            }
            .into(),
        );
        state.pending_decision = Some(PendingDecision {
            player_id: context.controller.clone(),
            kind: DecisionKind::ChooseObjects {
                min: NO_CARD,
                max: ONE,
                legal,
                reveal_hidden: true,
                allow_repeats: false,
            },
            prompt: format!(
                "{KEEP_PROMPT_PREFIX}{}{KEEP_PROMPT_SUFFIX}",
                card_type_name(*card_type)
            ),
            continuation: continuation(
                context,
                work,
                completion,
                AnswerContinuation::Extended(ExtendedAnswer::MoveChosen {
                    destination: ZoneType::Hand,
                }),
            ),
        });
        return;
    }
}

fn card_type_name(card_type: CardType) -> String {
    format!("{card_type:?}").to_lowercase()
}
