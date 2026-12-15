use std::collections::BTreeSet;

use rand::seq::SliceRandom;
use rand::Rng;

use crate::game::card::ObjectId;
use crate::game::state::{GameState, GameStatus};

use super::{validate_player, ActionError};

/// CR 103.5
const OPENING_HAND_SIZE: usize = 7;

/// A game needs an opponent before it can start.
const MIN_PLAYERS_TO_START: usize = 2;

fn player_not_found(player_id: &str) -> ActionError {
    ActionError::PlayerNotFound(player_id.to_string())
}

/// Marks a player ready or not ready in the lobby. Returns true when this
/// makes every player ready.
///
/// CR 103.1: once everyone is ready, a random player gets to choose who takes
/// the first turn.
pub fn set_ready(state: &mut GameState, player_id: &str, ready: bool) -> Result<bool, ActionError> {
    if state.status != GameStatus::WaitingForPlayers {
        return Err(ActionError::Illegal("game is not in lobby phase".into()));
    }

    state
        .get_player_mut(player_id)
        .ok_or_else(|| player_not_found(player_id))?
        .pregame
        .ready = ready;

    let all_ready = state.players.len() >= MIN_PLAYERS_TO_START
        && state.players.iter().all(|p| p.pregame.ready);

    if all_ready {
        let chooser_index = state.rng.gen_range(0..state.players.len());
        state.play_order_chooser = Some(state.players[chooser_index].id.clone());
        state.status = GameStatus::ChoosingPlayOrder;
    }

    Ok(all_ready)
}

/// CR 103.1: the chosen player picks who goes first. Turn order is the lobby
/// join order, rotated so that the chosen player starts.
pub fn choose_first_player(
    state: &mut GameState,
    player_id: &str,
    first_player_id: &str,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;

    if state.status != GameStatus::ChoosingPlayOrder {
        return Err(ActionError::Illegal(
            "not in choosing play order phase".into(),
        ));
    }

    if state.play_order_chooser.as_deref() != Some(player_id) {
        return Err(ActionError::Illegal(
            "you are not the play order chooser".into(),
        ));
    }

    let first_index = state
        .living_turn_order
        .iter()
        .position(|id| id == first_player_id)
        .ok_or_else(|| ActionError::Illegal("chosen player not in game".into()))?;
    state.living_turn_order.rotate_left(first_index);
    state.starting_turn_order = state.living_turn_order.clone();
    state.active_player_index = 0;
    state.priority_index = 0;

    state.status = GameStatus::ResolvingMulligans;
    for player_id in state.living_turn_order.clone() {
        draw_opening_hand(state, &player_id);
    }

    state.record_action();
    Ok(())
}

/// CR 103.5: London mulligan. The hand is shuffled into the library and the
/// player draws a new opening hand.
pub fn mulligan(state: &mut GameState, player_id: &str) -> Result<(), ActionError> {
    let has_kept = state
        .get_player(player_id)
        .ok_or_else(|| player_not_found(player_id))?
        .pregame
        .has_kept;

    if state.status != GameStatus::ResolvingMulligans {
        return Err(ActionError::Illegal("not in mulligan phase".into()));
    }

    if has_kept {
        return Err(ActionError::Illegal("already kept hand".into()));
    }

    let zones = state
        .player_zones
        .get_mut(player_id)
        .ok_or_else(|| player_not_found(player_id))?;
    let hand = std::mem::take(&mut zones.hand);
    zones.library.extend(hand);
    zones.library.shuffle(&mut state.rng);

    state
        .get_player_mut(player_id)
        .ok_or_else(|| player_not_found(player_id))?
        .pregame
        .mulligan_count += 1;

    draw_opening_hand(state, player_id);

    state.record_action();
    Ok(())
}

/// CR 103.5: keep the hand. A player who took N mulligans puts N cards from
/// the hand on the bottom of the library.
pub fn keep_hand(
    state: &mut GameState,
    player_id: &str,
    cards_to_bottom: &[ObjectId],
) -> Result<(), ActionError> {
    let mulligan_count = state
        .get_player(player_id)
        .ok_or_else(|| player_not_found(player_id))?
        .pregame
        .mulligan_count;

    if state.status != GameStatus::ResolvingMulligans {
        return Err(ActionError::Illegal("not in mulligan phase".into()));
    }

    if cards_to_bottom.len() != mulligan_count as usize {
        return Err(ActionError::Illegal(format!(
            "must put exactly {} cards on bottom",
            mulligan_count
        )));
    }

    let distinct: BTreeSet<ObjectId> = cards_to_bottom.iter().copied().collect();
    if distinct.len() != cards_to_bottom.len() {
        return Err(ActionError::Illegal(
            "cards to put on bottom must be different cards".into(),
        ));
    }

    let zones = state
        .player_zones
        .get_mut(player_id)
        .ok_or_else(|| player_not_found(player_id))?;

    if !distinct.is_subset(&zones.hand) {
        return Err(ActionError::Illegal("card is not in your hand".into()));
    }

    for &card_id in cards_to_bottom {
        zones.hand.remove(&card_id);
        // The top of the library is the last element.
        zones.library.insert(0, card_id);
    }

    state
        .get_player_mut(player_id)
        .ok_or_else(|| player_not_found(player_id))?
        .pregame
        .has_kept = true;

    if state.players.iter().all(|p| p.pregame.has_kept) {
        state.status = GameStatus::InProgress;
        state.turn_number = 1;
    }

    state.record_action();
    Ok(())
}

fn draw_opening_hand(state: &mut GameState, player_id: &str) {
    for _ in 0..OPENING_HAND_SIZE {
        state.draw_card(player_id);
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_keep_hand;
#[cfg(test)]
mod tests_set_ready;

/// CR 103.6: reveals a card from the opening hand for cards such as
/// Devourer of Destiny. It must happen before that player's first upkeep.
pub fn reveal_opening_hand_card(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    if !matches!(
        state.status,
        GameStatus::ResolvingMulligans | GameStatus::InProgress
    ) {
        return Err(ActionError::Illegal(
            "an opening hand can only be revealed before the game starts".into(),
        ));
    }
    if state.first_upkeeps_started.contains(player_id) {
        return Err(ActionError::Illegal(
            "the first upkeep has already started".into(),
        ));
    }
    if !state.is_in_hand(player_id, object_id) {
        return Err(ActionError::Illegal("card is not in your hand".into()));
    }
    state.opening_hand_revealed.insert(object_id);
    state.record_action();
    Ok(())
}
