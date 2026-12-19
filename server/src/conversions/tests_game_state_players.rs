use mtg_engine::game::state::tests_helper::two_player_game;

use super::game_state_output;
use super::tests_support::{ALICE, BOB};

#[test]
fn player_who_was_eliminated_is_reported_as_lost() {
    let mut state = two_player_game();
    state.eliminate_player(BOB);

    let players = game_state_output(&state, None).players;

    let lost: Vec<(&str, bool)> = players
        .iter()
        .map(|player| (player.player_id.as_str(), player.has_lost))
        .collect();
    assert_eq!(lost, [(ALICE, false), (BOB, true)]);
}
