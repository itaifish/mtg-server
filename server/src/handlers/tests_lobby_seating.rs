use mtg_engine::game::state::{GameState, GameStatus, Player};

use super::lobby::{seating_refusal, MAX_PLAYERS_PER_GAME};

const TEST_RNG_SEED: u64 = 42;

fn lobby_with(players: usize) -> GameState {
    let players = (0..players)
        .map(|seat| Player::new(format!("player-{seat}"), format!("Player {seat}")))
        .collect();
    GameState::new("game", "Seating", players, TEST_RNG_SEED)
}

#[test]
fn a_lobby_with_a_free_seat_accepts_a_player() {
    assert_eq!(seating_refusal(&lobby_with(MAX_PLAYERS_PER_GAME - 1)), None);
}

#[test]
fn a_full_lobby_refuses_another_player() {
    let refusal = seating_refusal(&lobby_with(MAX_PLAYERS_PER_GAME));

    assert_eq!(refusal, Some("game is full"));
}

#[test]
fn a_started_game_refuses_another_player() {
    let mut state = lobby_with(1);
    state.status = GameStatus::InProgress;

    assert_eq!(
        seating_refusal(&state),
        Some("game is not accepting players")
    );
}

#[test]
fn the_lobby_seats_two_players() {
    assert_eq!(MAX_PLAYERS_PER_GAME, 2);
}
