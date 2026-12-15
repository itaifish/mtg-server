use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect, ObjectAction, ObjectRef};
use crate::game::effect::Effect;
use crate::game::keyword::Keyword;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, DecisionKind, GameState, PendingDecision, ResolutionCompletion,
    ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::refs::{eval_value, referenced_objects};
use super::{continuation, unhandled};

const BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
const BASIC_LANDS_PROMPT: &str = "Choose a land of each basic land type to destroy. Choose a land \
                                   once for each of its basic land types.";

/// Effects that sacrifice, counter, exile or destroy objects.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        ExtendedEffect::Sacrifice { target } => {
            for object_id in referenced_objects(state, target, context)? {
                if state.battlefield.contains(&object_id) {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        // CR 701.6a
        ExtendedEffect::CounterSpell { spell } => {
            let spells = match spell {
                ObjectRef::Spec(spec) => referenced_objects(state, spec, context)?,
                ObjectRef::Bound(object_id) => vec![*object_id],
                ObjectRef::EventObject => vec![],
            };
            for object_id in spells {
                if state.stack.contains(&object_id) {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        ExtendedEffect::ExileIfManaValueAtMost { target, limit } => {
            let limit = eval_value(state, limit, context)?;
            for object_id in referenced_objects(state, target, context)? {
                if state.find_zone(object_id).is_some() && state.mana_value(object_id) <= limit {
                    state.move_object(object_id, ZoneType::Exile);
                }
            }
        }
        ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { counter } => {
            destroy_nonland_with_mana_value_of_counters(state, context, counter);
        }
        ExtendedEffect::DestroyOneBasicLandOfEachType => {
            ask_basic_lands(state, context, work, completion);
        }
        ExtendedEffect::OnObjects { objects, action } => {
            for object in objects {
                if !state.is_at_epoch(object) {
                    continue;
                }
                match action {
                    ObjectAction::Sacrifice => state.send_to_graveyard(object.object_id),
                    ObjectAction::ReturnToHand => {
                        state.move_object(object.object_id, ZoneType::Hand);
                    }
                }
            }
        }
        _ => return Err(unhandled(effect)),
    }
    Ok(())
}

fn destroy_nonland_with_mana_value_of_counters(
    state: &mut GameState,
    context: &ResolutionContext,
    counter: &CounterType,
) {
    let amount = state
        .objects
        .get(&context.source_id)
        .map_or(0, |card| card.counter_count(counter));
    let victims: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            state.effective_card(*id).is_some_and(|card| {
                !card.card_types.contains(&CardType::Land) && state.mana_value(*id) == amount
            }) && !state.has_effective_keyword(*id, &Keyword::Indestructible)
        })
        .collect();
    for object_id in victims {
        state.send_to_graveyard(object_id);
    }
}

/// "Choose a land of each basic land type": the player answers with one
/// land per basic land type on the battlefield. A land with several basic
/// land types can be the choice for each of them.
fn ask_basic_lands(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let types = basic_land_types_present(state);
    if types.is_empty() {
        return;
    }
    let legal: Vec<SpellTarget> = state
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            state.effective_card(*id).is_some_and(|card| {
                card.card_types.contains(&CardType::Land)
                    && card
                        .subtypes
                        .iter()
                        .any(|subtype| BASIC_LAND_TYPES.contains(&subtype.as_str()))
            })
        })
        .map(SpellTarget::Object)
        .collect();
    let count = u32::try_from(types.len()).unwrap_or(u32::MAX);
    let answer = AnswerContinuation::Extended(ExtendedAnswer::ChooseBasicLands { types });
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: count,
            max: count,
            legal,
            reveal_hidden: false,
            allow_repeats: true,
        },
        prompt: BASIC_LANDS_PROMPT.into(),
        continuation: continuation(context, work, completion, answer),
    });
}

fn basic_land_types_present(state: &GameState) -> Vec<String> {
    BASIC_LAND_TYPES
        .iter()
        .filter(|land_type| {
            state.battlefield.iter().any(|id| {
                state.effective_card(*id).is_some_and(|card| {
                    card.card_types.contains(&CardType::Land)
                        && card.subtypes.iter().any(|subtype| subtype == *land_type)
                })
            })
        })
        .map(|land_type| (*land_type).to_string())
        .collect()
}
