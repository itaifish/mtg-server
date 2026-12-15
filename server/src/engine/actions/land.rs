use crate::game::card::ObjectId;
use crate::game::state::GameState;

use super::etb::{enter_battlefield, Entry};
use super::legality::{check_land_play, validate_player};
use super::{check_state_and_triggers, ActionError};

/// CR 305.1: playing a land is a special action that does not use the stack.
pub fn play_land(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    check_land_play(state, player_id, object_id)?;
    // CR 712.12: a player who plays the back face of a modal double-faced
    // card puts it onto the battlefield with that face up.
    if let Some(card) = state
        .objects
        .get_mut(&object_id)
        .filter(|card| card.has_modal_land_back())
    {
        card.transform();
    }

    // CR 305.2: a land that waits in the hand for a choice is not played
    // yet. Answering the choice counts it.
    if enter_battlefield(state, object_id)? == Entry::Entered {
        state.lands_played_this_turn += 1;
    }
    state.record_action();

    check_state_and_triggers(state);
    Ok(())
}
