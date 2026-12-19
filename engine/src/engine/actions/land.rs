use crate::game::card::ObjectId;
use crate::game::state::{AnswerContinuation, GameState};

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
    let plays_back_face = turn_modal_land_face_up(state, object_id);

    // CR 305.2: a land that waits in the hand for a choice is not played
    // yet. Answering the choice counts it.
    state.land_play = Some(object_id);
    let entry = enter_battlefield(state, object_id);
    if !matches!(entry, Ok(Entry::AwaitsChoice)) {
        state.land_play = None;
    }
    match entry? {
        Entry::Entered => state.lands_played_this_turn += 1,
        Entry::AwaitsChoice if plays_back_face => wait_with_front_face_up(state, object_id),
        Entry::AwaitsChoice => {}
    }
    state.record_action();

    check_state_and_triggers(state);
    Ok(())
}

/// CR 712.12: a player who plays the back face of a modal double-faced card
/// puts it onto the battlefield with that face up. Returns whether the card
/// was turned over.
pub(super) fn turn_modal_land_face_up(state: &mut GameState, object_id: ObjectId) -> bool {
    let Some(card) = state
        .objects
        .get_mut(&object_id)
        .filter(|card| card.has_modal_land_back())
    else {
        return false;
    };
    card.transform();
    true
}

/// CR 712.8a: in the hand the card has only its front face, so it waits for
/// the entry payment that way. Answering the payment turns the land face up
/// again.
fn wait_with_front_face_up(state: &mut GameState, object_id: ObjectId) {
    let Some(AnswerContinuation::EnterBattlefield { back_face_up, .. }) = state
        .pending_decision
        .as_mut()
        .map(|decision| &mut decision.continuation.answer)
    else {
        return;
    };
    *back_face_up = true;
    if let Some(card) = state.objects.get_mut(&object_id) {
        card.reset_to_front_face();
    }
}
