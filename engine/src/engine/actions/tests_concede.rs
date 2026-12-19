use super::concede::{ALREADY_LOST, GAME_IS_OVER};
use super::{concede, ActionError};
use crate::engine::legal_actions::for_player;
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::{GameState, GameStatus, Player};

const SEED: u64 = 7;

fn three_player_game() -> GameState {
    let mut state = GameState::new(
        "game3",
        "Three Players",
        vec![
            Player::new("alice", "Alice"),
            Player::new("bob", "Bob"),
            Player::new("carol", "Carol"),
        ],
        SEED,
    );
    state.status = GameStatus::InProgress;
    state
}

fn refusal(result: Result<(), ActionError>) -> String {
    match result {
        Err(ActionError::Illegal(reason)) => reason,
        other => panic!("expected an illegal action, got {other:?}"),
    }
}

#[test]
fn the_winner_cannot_concede_a_finished_game() {
    let mut state = two_player_game();
    concede(&mut state, "alice").unwrap();

    assert_eq!(refusal(concede(&mut state, "bob")), GAME_IS_OVER);
    assert_eq!(state.living_turn_order, ["bob"]);
    assert_eq!(state.active_player().id, "bob");
}

#[test]
fn a_player_who_lost_cannot_concede_again() {
    let mut state = three_player_game();
    concede(&mut state, "alice").unwrap();
    let actions = state.action_count;

    assert_eq!(refusal(concede(&mut state, "alice")), ALREADY_LOST);
    assert_eq!(state.status, GameStatus::InProgress);
    assert_eq!(state.action_count, actions);
}

#[test]
fn a_finished_game_offers_no_actions() {
    let mut state = two_player_game();
    concede(&mut state, "alice").unwrap();

    assert!(for_player(&state, "alice").is_empty());
    assert!(for_player(&state, "bob").is_empty());
}
