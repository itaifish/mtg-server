use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, GameStatus, Player};
use mtg_server_sdk::error::OfferRematchError;

use super::rematch::{check_offered_lobby, LOBBY_NOT_OPEN};
use crate::handlers::lobby::MAX_PLAYERS_PER_GAME;
use crate::player_tokens::PlayerTokens;
use crate::store::StoredGame;

const LOBBY: &str = "lobby";
const RNG_SEED: u64 = 9;

/// A lobby with `seated` players and the token of its first player.
fn lobby(seated: usize) -> (StoredGame, String) {
    let players = (0..seated)
        .map(|seat| Player::new(format!("player-{seat}"), "Player"))
        .collect();
    let state = GameState::new(LOBBY, "Rematch", players, RNG_SEED);
    let mut tokens = PlayerTokens::default();
    let first_token = tokens.issue(&state.players[0].id);
    for player in &state.players[1..] {
        tokens.issue(&player.id);
    }
    (
        StoredGame::new(state, tokens, Format::Standard),
        first_token,
    )
}

fn is_refused_as_not_open(result: Result<(), OfferRematchError>) -> bool {
    matches!(
        result,
        Err(OfferRematchError::IllegalActionError(error)) if error.message == LOBBY_NOT_OPEN
    )
}

fn is_unauthorized(result: Result<(), OfferRematchError>) -> bool {
    matches!(result, Err(OfferRematchError::UnauthorizedError(_)))
}

#[test]
fn a_player_offers_the_lobby_they_sit_in() {
    let (lobby, token) = lobby(1);

    assert!(check_offered_lobby(Some(&lobby), Some(&token)).is_ok());
}

#[test]
fn an_offer_without_a_lobby_token_is_unauthorized() {
    let (lobby, _token) = lobby(1);

    assert!(is_unauthorized(check_offered_lobby(Some(&lobby), None)));
}

#[test]
fn an_offer_of_a_lobby_of_a_stranger_is_unauthorized() {
    let (lobby_of_stranger, _token) = lobby(1);
    let (_lobby, token_of_another_lobby) = lobby(1);

    assert!(is_unauthorized(check_offered_lobby(
        Some(&lobby_of_stranger),
        Some(&token_of_another_lobby)
    )));
}

#[test]
fn a_game_that_does_not_exist_is_not_an_open_lobby() {
    let (_lobby, token) = lobby(1);

    assert!(is_refused_as_not_open(check_offered_lobby(
        None,
        Some(&token)
    )));
}

#[test]
fn a_lobby_with_no_free_seat_is_not_open() {
    let (full, token) = lobby(MAX_PLAYERS_PER_GAME);

    assert!(is_refused_as_not_open(check_offered_lobby(
        Some(&full),
        Some(&token)
    )));
}

#[test]
fn a_game_that_started_is_not_an_open_lobby() {
    let (mut started, token) = lobby(1);
    started.state.status = GameStatus::InProgress;

    assert!(is_refused_as_not_open(check_offered_lobby(
        Some(&started),
        Some(&token)
    )));
}
