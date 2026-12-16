use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, ContinuousEffect, Duration, Layer, Modification,
};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedEffect, ObjectAction, ObjectRef};
use crate::game::effect::{ControllerFilter, Effect, Selector, TargetSpec};
use crate::game::event::name_attacked_player;
use crate::game::state::{GameState, ResolutionCompletion, ResolutionContext};
use crate::game::zone::ZoneType;

use super::super::basic_lands::{ask_basic_land, basic_land_types_present, destroy_chosen};
use super::super::refs::{eval_value, referenced_objects};
use super::unhandled;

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
                state.sacrifice_by_controller(object_id);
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
                state.counter_stack_entry(object_id);
            }
        }
        ExtendedEffect::CounterSpellExiling { spell } => {
            let spells = match spell {
                ObjectRef::Spec(spec) => referenced_objects(state, spec, context)?,
                ObjectRef::Bound(object_id) => vec![*object_id],
                ObjectRef::EventObject => vec![],
            };
            for object_id in spells {
                state.counter_stack_entry_to(object_id, ZoneType::Exile);
            }
        }
        ExtendedEffect::ExileGraveyardCard {
            target,
            life_if_creature,
            draw_if_noncreature,
        } => {
            for object_id in referenced_objects(state, target, context)? {
                let was_creature = state
                    .objects
                    .get(&object_id)
                    .is_some_and(|card| card.definition.card_types.contains(&CardType::Creature));
                if state.find_zone(object_id).is_some() {
                    state.move_object(object_id, ZoneType::Exile);
                }
                if was_creature {
                    state.gain_life(&context.controller, *life_if_creature);
                } else {
                    state.draw_cards(&context.controller, *draw_if_noncreature);
                }
            }
        }
        // CR 701.6a, 701.7a: the target's mode follows the zone it is in.
        ExtendedEffect::DrownInTheLoch { target } => {
            for object_id in referenced_objects(state, target, context)? {
                let on_stack = state.stack.contains(&object_id);
                let controller = if on_stack {
                    state
                        .stack
                        .entry(object_id)
                        .map(|entry| entry.controller.clone())
                } else {
                    state
                        .objects
                        .get(&object_id)
                        .map(|card| card.controller().clone())
                };
                let Some(controller) = controller else {
                    continue;
                };
                let graveyard_size = state
                    .player_zones
                    .get(&controller)
                    .map_or(0, |zones| zones.graveyard.len());
                if state.mana_value(object_id) > super::count(graveyard_size) {
                    continue;
                }
                if on_stack {
                    state.counter_stack_entry(object_id);
                } else if state.battlefield.contains(&object_id) {
                    state.destroy(object_id);
                }
            }
        }
        ExtendedEffect::ModifyPowerToughnessByX {
            target,
            power_per_x,
            toughness_per_x,
        } => {
            let power = i32::try_from(context.x)
                .unwrap_or(i32::MAX)
                .saturating_mul(*power_per_x);
            let toughness = i32::try_from(context.x)
                .unwrap_or(i32::MAX)
                .saturating_mul(*toughness_per_x);
            let controller = match target {
                TargetSpec::Each(Selector::Creatures { controller, .. }) => controller.clone(),
                _ => ControllerFilter::Any,
            };
            let affected = AffectedFilter {
                controller,
                card_types: vec![CardType::Creature],
                subtypes: vec![],
                supertypes: vec![],
                excluded_supertypes: vec![],
                exclude_source: false,
            };
            state.add_continuous_effect(ContinuousEffect::new(
                context.source_id,
                Layer::PowerToughnessC,
                Duration::UntilEndOfTurn,
                AffectedSelector::Filter(affected),
                Modification::ModifyPT { power, toughness },
            ));
        }
        ExtendedEffect::ContinuousUntilNextTurn {
            affected,
            layer,
            modification,
        } => {
            let mut modification = modification.clone();
            if let Modification::AddTriggeredAbility(ability) = &mut modification {
                name_attacked_player(ability, &context.controller);
            }
            state.add_continuous_effect(ContinuousEffect::new(
                context.source_id,
                *layer,
                Duration::UntilNextTurn(context.controller.clone()),
                AffectedSelector::Filter(affected.clone()),
                modification,
            ));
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
            let types = basic_land_types_present(state);
            if let Some(chosen) = ask_basic_land(state, context, work, completion, &types, vec![]) {
                destroy_chosen(state, &chosen);
            }
        }
        ExtendedEffect::Regenerate { target } => {
            for object_id in referenced_objects(state, target, context)? {
                state.add_regeneration_shield(object_id);
            }
        }
        ExtendedEffect::OnObjects { objects, action } => {
            for object in objects {
                if !state.is_at_epoch(object) {
                    continue;
                }
                match action {
                    ObjectAction::Sacrifice => state.sacrifice_by_controller(object.object_id),
                    ObjectAction::ReturnToHand => {
                        state.move_object(object.object_id, ZoneType::Hand);
                    }
                    ObjectAction::Warp => state.exile_warped(object.object_id),
                    ObjectAction::Exile => {
                        state.move_object(object.object_id, ZoneType::Exile);
                    }
                }
            }
        }
        ExtendedEffect::ReturnSourceToHand { from } => {
            let source_id = context.source_id;
            if state
                .find_zone(source_id)
                .is_some_and(|(zone, _)| zone == *from)
            {
                state.move_object(source_id, ZoneType::Hand);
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
            })
        })
        .collect();
    for object_id in victims {
        state.destroy(object_id);
    }
}
