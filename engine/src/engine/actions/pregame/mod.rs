use std::collections::BTreeSet;
use std::mem;

use rand::seq::SliceRandom;
use rand::Rng;

use crate::game::ability::LUCK_COUNTER;
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::event::TriggerFilter;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, GameStatus, PendingDecision,
};
use crate::game::zone::ZoneType;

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
    let hand = mem::take(&mut zones.hand);
    // CR 103.6b: a hand that goes back is not an opening hand, so none of
    // its cards stays revealed.
    state.opening_hand_revealed.retain(|id| !hand.contains(id));
    zones.library.extend(hand);
    zones.library.shuffle(&mut state.rng);

    state
        .get_player_mut(player_id)
        .ok_or_else(|| player_not_found(player_id))?
        .pregame
        .mulligan_count += 1;
    let mulligans = state
        .get_player(player_id)
        .ok_or_else(|| player_not_found(player_id))?
        .pregame
        .mulligan_count;
    state.log_mulligan(player_id, mulligans);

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

    let opening_hand = zones.hand.clone();
    let kept = opening_hand.len();
    state.log_kept_hand(player_id, kept, cards_to_bottom.len());
    let pregame = &mut state
        .get_player_mut(player_id)
        .ok_or_else(|| player_not_found(player_id))?
        .pregame;
    pregame.has_kept = true;
    pregame.opening_hand = opening_hand;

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

const REVEAL_TOO_LATE: &str = "a card is revealed from the opening hand before the first turn";
const NOT_IN_OPENING_HAND: &str = "the card is not in your opening hand";
const NO_REVEAL_ABILITY: &str = "the card cannot be revealed from the opening hand";
const ALREADY_REVEALED: &str = "the card is already revealed";

/// CR 103.6b: whether the card says it may be revealed from the opening
/// hand.
fn has_opening_hand_reveal(state: &GameState, object_id: ObjectId) -> bool {
    state.objects.get(&object_id).is_some_and(|card| {
        card.definition
            .abilities
            .triggered
            .get(&ZoneType::Hand)
            .into_iter()
            .flatten()
            .flat_map(|ability| &ability.filters)
            .any(|filter| matches!(filter, TriggerFilter::SourceRevealedFromOpeningHand))
    })
}

/// CR 103.5: the cards in the hand the player kept. A game saved before
/// the kept hand was recorded falls back to the hand it has now. Such a
/// game is still in the pre-first-turn window, where no card is drawn.
fn opening_hand(state: &GameState, player_id: &str) -> BTreeSet<ObjectId> {
    let Some(player) = state.get_player(player_id) else {
        return BTreeSet::new();
    };
    if !player.pregame.opening_hand.is_empty() {
        return player.pregame.opening_hand.clone();
    }
    if !player.pregame.has_kept {
        return BTreeSet::new();
    }
    state
        .player_zones
        .get(player_id)
        .map(|zones| zones.hand.clone())
        .unwrap_or_default()
}

/// CR 103.6a, 103.6b: the cards the player may reveal from the opening
/// hand, or begin the game with on the battlefield, now.
pub fn revealable_opening_hand_cards(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    if !state.is_before_first_turn() {
        return vec![];
    }
    opening_hand(state, player_id)
        .into_iter()
        .filter(|id| {
            state.is_in_hand(player_id, *id)
                && (has_opening_hand_reveal(state, *id) || may_begin_with(state, player_id, *id))
                && !state.opening_hand_revealed.contains(id)
        })
        .collect()
}

/// CR 103.6, 103.6b: once every player has kept, a player may reveal a card
/// that says so from the opening hand. Each card is revealed only once.
pub fn reveal_opening_hand_card(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    if !state.is_before_first_turn() {
        return Err(ActionError::Illegal(REVEAL_TOO_LATE.into()));
    }
    let in_opening_hand = opening_hand(state, player_id).contains(&object_id)
        && state.is_in_hand(player_id, object_id);
    if !in_opening_hand {
        return Err(ActionError::Illegal(NOT_IN_OPENING_HAND.into()));
    }
    let begins_on_battlefield = state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.casting.opening_hand_battlefield);
    if begins_on_battlefield && may_begin_with(state, player_id, object_id) {
        return begin_with_opening_hand_permanent(state, player_id, object_id);
    }
    if !has_opening_hand_reveal(state, object_id) {
        return Err(ActionError::Illegal(NO_REVEAL_ABILITY.into()));
    }
    if !state.opening_hand_revealed.insert(object_id) {
        return Err(ActionError::Illegal(ALREADY_REVEALED.into()));
    }
    state.record_action();
    Ok(())
}

const NOT_OPENING_HAND_PERMANENT: &str = "the card cannot begin the game on the battlefield";
const LUCK_COUNTERS: u32 = 1;
const EXILED_FROM_HAND: u32 = 1;
const EXILE_FROM_HAND_PROMPT: &str = "Choose a card to exile from your hand";

/// CR 103.6a: after mulligans, a player may put a card that says so from
/// their opening hand onto the battlefield.
pub fn begin_with_opening_hand_permanent(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    if !state.is_before_first_turn() {
        return Err(ActionError::Illegal(REVEAL_TOO_LATE.into()));
    }
    let in_opening_hand = opening_hand(state, player_id).contains(&object_id)
        && state.is_in_hand(player_id, object_id);
    if !in_opening_hand {
        return Err(ActionError::Illegal(NOT_IN_OPENING_HAND.into()));
    }
    if !may_begin_with(state, player_id, object_id) {
        return Err(ActionError::Illegal(NOT_OPENING_HAND_PERMANENT.into()));
    }
    super::etb::enter_battlefield_under(state, object_id, player_id, None)?;
    let lucky = state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.casting.opening_hand_luck);
    if lucky && state.battlefield.contains(&object_id) {
        state.put_counters(
            object_id,
            CounterType::Named(LUCK_COUNTER.into()),
            LUCK_COUNTERS,
        );
        ask_exile_from_hand(state, player_id);
    }
    state.record_action();
    Ok(())
}

/// CR 103.6a: the card may begin the game on the battlefield for this
/// player. Gemstone Caverns may do so only for a player who is not the
/// starting player.
pub fn may_begin_with(state: &GameState, player_id: &str, object_id: ObjectId) -> bool {
    let Some(casting) = state
        .objects
        .get(&object_id)
        .map(|card| &card.definition.casting)
    else {
        return false;
    };
    let starting_player = state
        .starting_turn_order
        .first()
        .is_some_and(|starting| starting == player_id);
    casting.opening_hand_battlefield && !(casting.opening_hand_luck && starting_player)
}

/// Gemstone Caverns: "If you do, exile a card from your hand."
fn ask_exile_from_hand(state: &mut GameState, player_id: &str) {
    let hand: Vec<SpellTarget> = state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .hand
                .iter()
                .copied()
                .map(SpellTarget::Object)
                .collect()
        })
        .unwrap_or_default();
    if hand.is_empty() {
        return;
    }
    state.pending_decision = Some(PendingDecision {
        player_id: player_id.to_string(),
        kind: DecisionKind::ChooseObjects {
            min: EXILED_FROM_HAND,
            max: EXILED_FROM_HAND,
            legal: hand,
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt: EXILE_FROM_HAND_PROMPT.into(),
        continuation: Continuation::after(AnswerContinuation::Extended(
            ExtendedAnswer::MoveChosen {
                destination: ZoneType::Exile,
            },
        )),
    });
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_keep_hand;
#[cfg(test)]
mod tests_mulligan_log;
#[cfg(test)]
mod tests_reveal;
#[cfg(test)]
mod tests_set_ready;
