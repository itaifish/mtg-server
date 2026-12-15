use crate::game::card::CardInstance;
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::effect::{Effect, TargetSpec};
use crate::game::keyword::Keyword;
use crate::game::state::{GameState, ResolutionContext};
use crate::game::zone::ZoneType;

use super::super::ActionError;
use super::extended::add_continuous;
use super::refs::{eval_value, permanent, permanent_mut, referenced_objects};
use super::unimplemented;

/// Effects that change, move or remove objects.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    match effect {
        Effect::Destroy { target } => destroy(state, target, context)?,
        // CR 701.13a
        Effect::Exile { target } => move_existing(state, target, context, ZoneType::Exile)?,
        Effect::Bounce { target } => move_existing(state, target, context, ZoneType::Hand)?,
        // CR 701.26a
        Effect::Tap { target } => {
            for_each_permanent(state, target, context, |card| card.tapped = true)?;
        }
        // CR 701.26b
        Effect::Untap { target } => {
            for_each_permanent(state, target, context, |card| card.tapped = false)?;
        }
        Effect::AddCounters {
            target,
            counter,
            count,
        } => {
            let count = eval_value(state, count, context)?;
            for_each_permanent(state, target, context, |card| {
                card.add_counters(counter.clone(), count);
            })?;
        }
        Effect::RemoveCounters {
            target,
            counter,
            count,
        } => {
            let count = eval_value(state, count, context)?;
            for_each_permanent(state, target, context, |card| {
                card.remove_counters(counter, count);
            })?;
        }
        // CR 701.6a
        Effect::Counter { target } => {
            for object_id in referenced_objects(state, target, context)? {
                if state.stack.contains(&object_id) {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        Effect::SetTapped { object_id, tapped } => {
            if let Some(card) = state.objects.get_mut(object_id) {
                card.tapped = *tapped;
            }
        }
        // CR 611.2a, 613.4c: the change lasts until end of turn.
        Effect::ModifyPowerToughness {
            target,
            power,
            toughness,
        } => {
            let objects = referenced_objects(state, target, context)?;
            let modification = Modification::ModifyPT {
                power: *power,
                toughness: *toughness,
            };
            let layer = Layer::PowerToughnessC;
            let duration = Duration::UntilEndOfTurn;
            add_continuous(state, context, objects, layer, modification, duration);
        }
        _ => return Err(unimplemented(effect)),
    }
    Ok(())
}

/// CR 701.8a
/// CR 702.12b: a permanent with indestructible cannot be destroyed.
fn destroy(
    state: &mut GameState,
    target: &TargetSpec,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    for object_id in referenced_objects(state, target, context)? {
        let can_be_destroyed = permanent(state, object_id).is_some()
            && !state.has_effective_keyword(object_id, &Keyword::Indestructible);
        if can_be_destroyed {
            state.send_to_graveyard(object_id);
        }
    }
    Ok(())
}

fn move_existing(
    state: &mut GameState,
    target: &TargetSpec,
    context: &ResolutionContext,
    zone: ZoneType,
) -> Result<(), ActionError> {
    for object_id in referenced_objects(state, target, context)? {
        if state.find_zone(object_id).is_some() {
            state.move_object(object_id, zone);
        }
    }
    Ok(())
}

fn for_each_permanent(
    state: &mut GameState,
    target: &TargetSpec,
    context: &ResolutionContext,
    mut change: impl FnMut(&mut CardInstance),
) -> Result<(), ActionError> {
    for object_id in referenced_objects(state, target, context)? {
        if let Some(card) = permanent_mut(state, object_id) {
            change(card);
        }
    }
    Ok(())
}
