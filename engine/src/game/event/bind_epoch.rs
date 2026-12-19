use std::slice;

use crate::game::card::ObjectId;
use crate::game::effect::domain::DomainEffect;
use crate::game::effect::extended::{
    ExtendedCondition, ExtendedEffect, ExtendedFilter, ObjectEpoch, ObjectRef,
};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{Condition, Effect, Filter, Selector};
use crate::game::state::GameState;

use super::filter::event_object_id;
use super::GameEvent;

/// CR 400.7: "untap it" names the permanent the event was about, as it was
/// when the ability triggered.
pub(super) fn bind_untap_epoch(state: &GameState, effect: &mut Effect) {
    let Effect::Extended(extended) = effect else {
        return;
    };
    let ExtendedEffect::Ramp(RampEffect::UntapObject {
        object: ObjectRef::Bound(object_id),
    }) = extended.as_ref()
    else {
        return;
    };
    if let Some(object) = state.object_epoch(*object_id) {
        **extended = ExtendedEffect::Ramp(RampEffect::UntapPermanent { object });
    }
}

/// CR 400.7: an ability that names its source means the object the
/// source was when the ability triggered.
pub(super) fn bind_source_epoch(state: &GameState, source_id: ObjectId, effect: &mut Effect) {
    let Effect::Extended(extended) = effect else {
        return;
    };
    match extended.as_mut() {
        ExtendedEffect::Toolbox(ToolboxEffect::ReturnSourceFromGraveyard { epoch, .. }) => {
            *epoch = state
                .objects
                .get(&source_id)
                .map(|source| source.zone_timestamp);
        }
        // CR 610.3b
        ExtendedEffect::Domain(DomainEffect::ExileUntilSourceLeaves { source, .. }) => {
            *source = state.object_epoch(source_id);
        }
        _ => {}
    }
}

/// CR 603.4, 400.7: the intervening "if" of a trigger names the object of
/// the event as it was when the ability triggered, for both checks.
pub(super) fn bind_event_epoch_in_effect(
    state: &GameState,
    event: &GameEvent,
    effect: &mut Effect,
) {
    let epoch = event_epoch(state, event);
    let mut current = effect;
    while let Effect::Conditional {
        condition,
        then_effect,
        ..
    } = current
    {
        bind_epoch_in_condition(condition, epoch);
        current = then_effect;
    }
}

pub(super) fn bind_event_epoch(state: &GameState, event: &GameEvent, condition: &mut Condition) {
    bind_epoch_in_condition(condition, event_epoch(state, event));
}

fn event_epoch(state: &GameState, event: &GameEvent) -> Option<ObjectEpoch> {
    event_object_id(event).and_then(|object_id| state.object_epoch(object_id))
}

fn bind_epoch_in_condition(condition: &mut Condition, epoch: Option<ObjectEpoch>) {
    match condition {
        Condition::ControlPermanent(selector) | Condition::OpponentControlsPermanent(selector) => {
            bind_epoch_in_selector(selector, epoch);
        }
        Condition::ControlsAll(selectors) => {
            for selector in selectors {
                bind_epoch_in_selector(selector, epoch);
            }
        }
        Condition::Extended(extended) => match extended {
            ExtendedCondition::Not(inner) => bind_epoch_in_condition(inner, epoch),
            ExtendedCondition::ControlPermanentOtherThanSource { selector }
            | ExtendedCondition::ControlsAtLeast { selector, .. }
            | ExtendedCondition::ControlsAtMost { selector, .. } => {
                bind_epoch_in_selector(selector, epoch);
            }
            _ => {}
        },
        _ => {}
    }
}

fn bind_epoch_in_selector(selector: &mut Selector, epoch: Option<ObjectEpoch>) {
    let (Selector::Creatures { filters, .. }
    | Selector::Permanents { filters, .. }
    | Selector::Players { filters }) = selector;
    bind_epoch_in_filters(filters, epoch);
}

fn bind_epoch_in_filters(filters: &mut [Filter], epoch: Option<ObjectEpoch>) {
    for filter in filters {
        let Filter::Extended(extended) = filter else {
            continue;
        };
        match extended {
            ExtendedFilter::OtherThanEventObject => {
                if let Some(epoch) = epoch {
                    *extended = ExtendedFilter::OtherThan(epoch);
                }
            }
            ExtendedFilter::Not(inner) => bind_epoch_in_filters(slice::from_mut(inner), epoch),
            ExtendedFilter::AnyOf(inner) => bind_epoch_in_filters(inner, epoch),
            _ => {}
        }
    }
}
