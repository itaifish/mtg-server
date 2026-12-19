use super::runner::{
    past_the_cap, progress_marks, stalled_at_turn_cap, Lows, PastTheCap, ProgressMark, TURN_CAP,
};
use crate::game::state::tests_helper::{add_object, two_player_game};

const ALICE: &str = "alice";
const LIFE: i32 = 20;
const LIBRARY: usize = 100;
const NO_POISON: u32 = 0;

#[test]
fn the_stall_rule_gives_a_game_ten_turns_to_make_progress() {
    assert!(!stalled_at_turn_cap(61, 51));
    assert!(stalled_at_turn_cap(61, 50));
    assert!(!stalled_at_turn_cap(61, 61));
}

#[test]
fn the_progress_mark_sees_a_player_draw_a_card() {
    let mut state = two_player_game();
    let card = add_object(&mut state, ALICE, Default::default());
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .library
        .push(card);
    let before = progress_marks(&state);
    state.player_zones.get_mut(ALICE).unwrap().library.pop();

    assert_eq!(before[0].0, state.players[0].life_total);
    assert_ne!(progress_marks(&state), before);
}

/// CR 104.3c: a game that still draws cards ends when a library runs out,
/// even when no life total changes. It reaches the turn cap, it is not a
/// stall.
#[test]
fn a_game_that_draws_toward_an_empty_library_is_not_a_stall() {
    let start: [ProgressMark; 2] = [(LIFE, LIBRARY, NO_POISON); 2];
    let mut lows = Lows::of(&start);
    let mut last_progress = 0;
    let first_turn_past = TURN_CAP + 1;
    for turn in 1..=first_turn_past {
        let drawn = LIBRARY - turn as usize;
        if lows.lower(&[(LIFE, drawn, NO_POISON), (LIFE, drawn, NO_POISON)]) {
            last_progress = turn;
        }
    }

    assert_eq!(last_progress, first_turn_past);
    assert_eq!(
        past_the_cap(first_turn_past, TURN_CAP, last_progress),
        PastTheCap::Capped
    );
}
