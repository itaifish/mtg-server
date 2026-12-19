use mtg_engine::engine::actions::concede;
use mtg_engine::game::state::tests_helper::two_player_game;
use mtg_engine::game::state::GameState;

use super::game_state_output;
use super::tests_support::{ALICE, BOB};

fn conceded_of(state: &GameState, player_id: &str) -> Option<bool> {
    game_state_output(state, Some(BOB))
        .players
        .into_iter()
        .find(|player| player.player_id == player_id)
        .expect("the player is in the game")
        .conceded
}

// CR 104.3a
#[test]
fn a_player_who_concedes_is_marked_as_conceded() {
    let mut state = two_player_game();

    concede(&mut state, ALICE).unwrap();

    assert_eq!(conceded_of(&state, ALICE), Some(true));
    assert_eq!(conceded_of(&state, BOB), None);
}

#[test]
fn a_player_who_has_not_conceded_has_no_mark() {
    let state = two_player_game();

    assert_eq!(conceded_of(&state, ALICE), None);
}
