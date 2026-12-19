use super::tests::{finish_current, two_seat_match, ALICE, BOB};
use super::{MatchDeck, MatchLength, MatchOutcome, MatchState, MatchStatus};
use crate::deck::format::Format;
use crate::game::state::Timestamp;

const STARTED: Timestamp = Timestamp::from_millis(1_000);
const DEADLINE: Timestamp = Timestamp::from_millis(2_000);
const AFTER_DEADLINE: Timestamp = Timestamp::from_millis(2_001);
const LATER_DEADLINE: Timestamp = Timestamp::from_millis(9_000);

/// A best-of-three after game 1, which Bob won, so Alice picks play or
/// draw. The limit ends at `DEADLINE`.
fn sideboarding() -> MatchState {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[ALICE], BOB);
    state.enforce_sideboarding_limit(STARTED, DEADLINE);
    state
}

fn submit(state: &mut MatchState, player_id: &str) {
    state
        .submit_deck(player_id, MatchDeck::default(), Format::Standard)
        .unwrap();
}

#[test]
fn the_match_is_a_draw_when_neither_player_submitted_a_deck_in_time() {
    let mut state = sideboarding();

    state.enforce_sideboarding_limit(AFTER_DEADLINE, LATER_DEADLINE);

    assert_eq!(state.outcome, Some(MatchOutcome::Drawn));
    assert_eq!(state.status(), MatchStatus::Finished);
    assert_eq!(state.winner(), None);
}

#[test]
fn the_match_is_a_draw_when_one_owes_a_deck_and_the_other_the_choice() {
    let mut state = sideboarding();
    submit(&mut state, ALICE);

    state.enforce_sideboarding_limit(AFTER_DEADLINE, LATER_DEADLINE);

    assert_eq!(state.outcome, Some(MatchOutcome::Drawn));
}

#[test]
fn the_deadline_is_shown_only_while_sideboarding_runs() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    assert_eq!(state.running_sideboarding_deadline(), None);

    finish_current(&mut state, &[ALICE], BOB);
    state.enforce_sideboarding_limit(STARTED, DEADLINE);
    assert_eq!(state.running_sideboarding_deadline(), Some(DEADLINE));

    state.enforce_sideboarding_limit(AFTER_DEADLINE, LATER_DEADLINE);
    assert_eq!(state.status(), MatchStatus::Finished);
    assert_eq!(state.running_sideboarding_deadline(), None);
}
