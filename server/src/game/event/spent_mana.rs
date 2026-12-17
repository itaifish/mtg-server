use crate::game::card::ObjectId;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::living_end::LivingEndEffect;
use crate::game::effect::Effect;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::GameEvent;

/// CR 603.4: "if {G}{G} was spent to cast it" is an intervening "if". It is
/// checked as the ability triggers, from the cast record the permanent has
/// as it enters. The mana spent on a cast never changes, so the trigger
/// keeps only the effect, and it still resolves after the permanent has
/// left the battlefield (CR 702.74a: an evoked creature is sacrificed).
/// Returns `None` when the ability does not trigger.
pub(super) fn bind_spent_mana(
    state: &GameState,
    source_id: ObjectId,
    event: &GameEvent,
    effect: &Effect,
) -> Option<Effect> {
    let Some(LivingEndEffect::IfColorSpentAtLeast {
        color,
        amount,
        effect: then_effect,
    }) = spent_condition(effect)
    else {
        return Some(effect.clone());
    };
    let spent = state
        .entering_cast_record(source_id, entered_from_stack(event, source_id))
        .map_or(0, |record| record.mana_of_color_spent(*color));
    (spent >= *amount).then(|| (**then_effect).clone())
}

fn spent_condition(effect: &Effect) -> Option<&LivingEndEffect> {
    let Effect::Extended(extended) = effect else {
        return None;
    };
    match extended.as_ref() {
        ExtendedEffect::LivingEnd(condition @ LivingEndEffect::IfColorSpentAtLeast { .. }) => {
            Some(condition)
        }
        _ => None,
    }
}

fn entered_from_stack(event: &GameEvent, source_id: ObjectId) -> bool {
    matches!(
        event,
        GameEvent::ZoneChange {
            object_id,
            from: Some(ZoneType::Stack),
            to: ZoneType::Battlefield,
            ..
        } if *object_id == source_id
    )
}
