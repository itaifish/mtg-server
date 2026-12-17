use crate::engine::actions::ActionError;
use crate::game::effect::domain::DomainEffect;
use crate::game::state::{GameState, ResolutionContext};
use crate::game::zone::ZoneType;

use super::super::refs::referenced_objects;

/// Effects of the Domain Zoo deck.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &DomainEffect,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    match effect {
        DomainEffect::ExileUntilSourceLeaves { target } => {
            // CR 610.3a, 610.3b: if the source left the battlefield before
            // the effect would exile, the object does not move.
            if !state.battlefield.contains(&context.source_id) {
                return Ok(());
            }
            for object_id in referenced_objects(state, target, context)? {
                if !state.battlefield.contains(&object_id) {
                    continue;
                }
                state.move_object(object_id, ZoneType::Exile);
                // CR 111.8: a token that left the battlefield is gone, so
                // only a card that reached exile is linked.
                if state.exile.contains(&object_id) {
                    state.link_exile_until_leaves(context.source_id, object_id);
                }
            }
        }
    }
    Ok(())
}
