use super::matchup::{Deck, Matchup};
use super::runner::{play, progress_marks, stalled_at_turn_cap, Outcome};
use super::style::Style;
use crate::game::state::tests_helper::{add_object, two_player_game};

const ALICE: &str = "alice";
const TRON_MIRROR: Matchup = Matchup {
    first: Deck::EldraziTron,
    second: Deck::EldraziTron,
};
/// The seed that ended turn 61 with no life change since turn 50, after
/// ten turns of both libraries still being drawn down.
const STALLED_SEED: u64 = 2785;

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
    let report = play(TRON_MIRROR, STALLED_SEED, Style::Classic, None);

    assert_eq!(report.failure(), None, "{:?}", report.outcome);
    assert!(matches!(
        report.outcome,
        Outcome::Capped | Outcome::Won { .. }
    ));
}
