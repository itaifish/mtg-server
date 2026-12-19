use crate::game::card::ObjectId;
use crate::game::effect::{Condition, Selector};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::ActionError;

/// The players and permanents that `selector` matches, where "you" is the
/// player `you`. Players come in turn order and permanents in object order.
pub(crate) fn select(
    state: &GameState,
    selector: &Selector,
    you: &str,
) -> Result<Vec<SpellTarget>, ActionError> {
    state.select(selector, you).map_err(unimplemented)
}

/// Whether `condition` is true for the player `you`.
pub(crate) fn condition_holds(
    state: &GameState,
    condition: &Condition,
    you: &str,
) -> Result<bool, ActionError> {
    state.condition_holds(condition, you).map_err(unimplemented)
}

/// As `condition_holds`, with the source that "other than this permanent"
/// filters refer to.
pub(crate) fn condition_holds_from(
    state: &GameState,
    condition: &Condition,
    you: &str,
    source_id: ObjectId,
) -> Result<bool, ActionError> {
    state
        .condition_holds_from(condition, you, Some(source_id))
        .map_err(unimplemented)
}

fn unimplemented(what: &'static str) -> ActionError {
    ActionError::Unimplemented(what.into())
}
