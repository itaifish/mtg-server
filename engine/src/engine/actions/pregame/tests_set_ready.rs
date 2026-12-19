use super::set_ready;
use crate::engine::actions::ActionError;
use crate::game::state::{GameState, GameStatus, Player};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const UNKNOWN_PLAYER: &str = "carol";
const TEST_RNG_SEED: u64 = 42;

fn lobby(player_ids: &[&str]) -> GameState {
    let players = player_ids.iter().map(|id| Player::new(*id, *id)).collect();
    GameState::new("game", "Test Game", players, TEST_RNG_SEED)
}

#[test]
fn one_ready_player_of_two_keeps_the_lobby_open() {
    let mut state = lobby(&[ALICE, BOB]);

    let all_ready = set_ready(&mut state, ALICE, true).unwrap();

    assert!(!all_ready);
    assert!(state.get_player(ALICE).unwrap().pregame.ready);
    assert_eq!(state.status, GameStatus::WaitingForPlayers);
    assert_eq!(state.play_order_chooser, None);
}

#[test]
fn last_ready_player_starts_the_play_order_choice() {
    let mut state = lobby(&[ALICE, BOB]);
    set_ready(&mut state, ALICE, true).unwrap();

    let all_ready = set_ready(&mut state, BOB, true).unwrap();

    assert!(all_ready);
    assert_eq!(state.status, GameStatus::ChoosingPlayOrder);
    let chooser = state
        .play_order_chooser
        .as_deref()
        .expect("a chooser is picked");
    assert!(state.has_player(chooser));
}

#[test]
fn chooser_depends_only_on_the_seed() {
    let choosers: Vec<_> = (0..2)
        .map(|_| {
            let mut state = lobby(&[ALICE, BOB]);
            set_ready(&mut state, ALICE, true).unwrap();
            set_ready(&mut state, BOB, true).unwrap();
            state.play_order_chooser
        })
        .collect();

    assert_eq!(choosers[0], choosers[1]);
}

#[test]
fn a_single_player_cannot_start_the_game() {
    let mut state = lobby(&[ALICE]);

    let all_ready = set_ready(&mut state, ALICE, true).unwrap();

    assert!(!all_ready);
    assert_eq!(state.status, GameStatus::WaitingForPlayers);
}

#[test]
fn a_player_can_take_ready_back() {
    let mut state = lobby(&[ALICE, BOB]);
    set_ready(&mut state, ALICE, true).unwrap();

    set_ready(&mut state, ALICE, false).unwrap();

    assert!(!state.get_player(ALICE).unwrap().pregame.ready);
}

#[test]
fn unknown_player_is_rejected() {
    let mut state = lobby(&[ALICE, BOB]);

    let result = set_ready(&mut state, UNKNOWN_PLAYER, true);

    assert!(matches!(result, Err(ActionError::PlayerNotFound(id)) if id == UNKNOWN_PLAYER));
}

#[test]
fn ready_is_rejected_after_the_lobby_closes() {
    let mut state = lobby(&[ALICE, BOB]);
    state.status = GameStatus::InProgress;

    let result = set_ready(&mut state, ALICE, true);

    assert!(matches!(result, Err(ActionError::Illegal(_))));
    assert!(!state.get_player(ALICE).unwrap().pregame.ready);
}
