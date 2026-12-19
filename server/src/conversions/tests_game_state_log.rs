use mtg_engine::game::state::tests_helper::{stack_library, two_player_game};

use super::game_state_output;
use super::tests_support::{ALICE, BOB};

#[test]
fn recent_events_are_sent_oldest_first_with_their_sequence() {
    let mut state = two_player_game();
    state.gain_life(ALICE, 2);
    state.lose_life(BOB, 3);

    let events = game_state_output(&state, None).recent_events;

    let texts: Vec<&str> = events.iter().map(|event| event.text.as_str()).collect();
    assert_eq!(texts, ["Alice gained 2 life", "Bob lost 3 life"]);
    let sequences: Vec<i64> = events.iter().map(|event| event.sequence).collect();
    assert_eq!(sequences, [0, 1]);
}

#[test]
fn every_viewer_gets_the_same_events_and_no_drawn_card_name() {
    let mut state = two_player_game();
    stack_library(&mut state, ALICE, &["Lightning Bolt"]);
    state.draw_card(ALICE);

    let for_alice = game_state_output(&state, Some(ALICE)).recent_events;
    let for_bob = game_state_output(&state, Some(BOB)).recent_events;

    assert_eq!(for_alice, for_bob);
    assert_eq!(for_bob.len(), 1);
    assert_eq!(for_bob[0].text, "Alice drew a card");
}
