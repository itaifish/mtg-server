use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};

use super::view::match_view;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const FIRST_GAME: &str = "game-1";

fn two_seat_match() -> MatchState {
    let mut state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        MatchSeat::new(ALICE, "Alice", MatchDeck::default()),
        FIRST_GAME,
        None,
    );
    state.add_seat(MatchSeat::new(BOB, "Bob", MatchDeck::default()));
    state
}

// CR 104.3a
#[test]
fn the_view_of_a_conceded_match_names_the_player_who_conceded() {
    let mut state = two_seat_match();
    state.concede(ALICE).unwrap();

    let view = match_view(&state, None).unwrap();

    assert_eq!(view.winner_id.as_deref(), Some(BOB));
    assert_eq!(view.conceded_by.as_deref(), Some(ALICE));
}

#[test]
fn the_view_of_a_running_match_names_nobody() {
    let view = match_view(&two_seat_match(), None).unwrap();

    assert_eq!(view.conceded_by, None);
}
