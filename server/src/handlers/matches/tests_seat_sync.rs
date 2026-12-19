use mtg_engine::deck::format::Format;
use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::{GameState, Player};

use super::seat_lobby_players;
use crate::player_tokens::PlayerTokens;
use crate::store::matches::StoredMatch;
use crate::store::StoredGame;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const CAROL: &str = "carol";
const GAME_ID: &str = "game-1";
const RNG_SEED: u64 = 11;

fn seat(player_id: &str) -> MatchSeat {
    MatchSeat::new(player_id, player_id, MatchDeck::default())
}

fn lobby_match(seated: &[&str]) -> StoredMatch {
    let mut state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        seat(seated[0]),
        GAME_ID,
        None,
    );
    for player_id in &seated[1..] {
        state.add_seat(seat(player_id));
    }
    StoredMatch::new(state, PlayerTokens::default(), Format::Standard)
}

/// The lobby game seating `seated`, with a token for each of them.
fn lobby(seated: &[&str]) -> (StoredGame, Vec<String>) {
    let players = seated
        .iter()
        .map(|player_id| Player::new(*player_id, *player_id))
        .collect();
    let state = GameState::new(GAME_ID, "Test", players, RNG_SEED);
    let mut tokens = PlayerTokens::default();
    let issued = seated
        .iter()
        .map(|player_id| tokens.issue(player_id))
        .collect();
    (StoredGame::new(state, tokens, Format::Standard), issued)
}

fn seat_ids(stored: &StoredMatch) -> Vec<&str> {
    stored
        .state
        .seats
        .iter()
        .map(|seat| seat.player_id.as_str())
        .collect()
}

#[test]
fn a_joined_player_still_seated_gets_a_seat_and_a_token() {
    let mut stored = lobby_match(&[ALICE]);
    let (game, tokens) = lobby(&[ALICE, BOB]);

    seat_lobby_players(&mut stored, &game, Some(&seat(BOB)));

    assert_eq!(seat_ids(&stored), [ALICE, BOB]);
    assert_eq!(
        stored.tokens.player_for(&tokens[1]).map(String::as_str),
        Some(BOB)
    );
}

#[test]
fn a_late_join_sync_after_the_player_left_adds_no_seat() {
    let mut stored = lobby_match(&[ALICE]);
    let (game, _) = lobby(&[ALICE]);

    seat_lobby_players(&mut stored, &game, Some(&seat(BOB)));

    assert_eq!(seat_ids(&stored), [ALICE]);
}

#[test]
fn a_departed_player_loses_the_seat_and_the_token() {
    let mut stored = lobby_match(&[ALICE, BOB]);
    let (mut game, tokens) = lobby(&[ALICE, BOB]);
    stored.tokens = game.tokens.clone();
    game.state.remove_player(BOB);
    game.tokens.revoke(BOB);

    seat_lobby_players(&mut stored, &game, None);

    assert_eq!(seat_ids(&stored), [ALICE]);
    assert!(stored.tokens.player_for(&tokens[1]).is_none());
    assert_eq!(
        stored.tokens.player_for(&tokens[0]).map(String::as_str),
        Some(ALICE)
    );
}

#[test]
fn a_seat_already_in_the_match_keeps_its_deck() {
    let mut stored = lobby_match(&[ALICE, BOB]);
    stored.state.seats[1].deck_submitted = true;
    let (game, _) = lobby(&[ALICE, BOB]);

    seat_lobby_players(&mut stored, &game, Some(&seat(BOB)));

    assert_eq!(seat_ids(&stored), [ALICE, BOB]);
    assert!(stored.state.seats[1].deck_submitted);
}

#[test]
fn a_seated_player_whose_sync_has_not_run_yet_is_not_invented() {
    let mut stored = lobby_match(&[ALICE]);
    let (game, _) = lobby(&[ALICE, CAROL]);

    seat_lobby_players(&mut stored, &game, None);

    assert_eq!(seat_ids(&stored), [ALICE]);
}
