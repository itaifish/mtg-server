use super::tests::{finish_current, two_seat_match, ALICE, BOB};
use super::{MatchDeck, MatchLength, MatchOutcome, MatchState, MatchStatus, PlayOrDraw};
use crate::deck::format::Format;
use crate::game::state::Timestamp;

const STARTED: Timestamp = Timestamp::from_millis(1_000);
const DEADLINE: Timestamp = Timestamp::from_millis(2_000);
const BEFORE_DEADLINE: Timestamp = Timestamp::from_millis(1_500);
const AFTER_DEADLINE: Timestamp = Timestamp::from_millis(2_001);
const LATER_DEADLINE: Timestamp = Timestamp::from_millis(9_000);

/// A best-of-three after game 1, which Alice lost, so Bob won and Alice
/// picks play or draw. The limit started at `STARTED` and ends at
/// `DEADLINE`.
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

fn won_by(state: &MatchState, player_id: &str) -> bool {
    matches!(
        &state.outcome,
        Some(MatchOutcome::Won { winner, conceded: true }) if winner == player_id
    )
}

#[test]
fn the_limit_starts_when_sideboarding_begins() {
    let state = sideboarding();

    assert_eq!(state.sideboarding_deadline, Some(DEADLINE));
}

#[test]
fn a_running_game_starts_no_limit() {
    let mut state = two_seat_match(MatchLength::BestOfThree);

    state.enforce_sideboarding_limit(STARTED, DEADLINE);

    assert_eq!(state.sideboarding_deadline, None);
}

#[test]
fn a_later_read_keeps_the_first_deadline() {
    let mut state = sideboarding();

    state.enforce_sideboarding_limit(BEFORE_DEADLINE, LATER_DEADLINE);

    assert_eq!(state.sideboarding_deadline, Some(DEADLINE));
    assert_eq!(state.status(), MatchStatus::Sideboarding);
}

#[test]
fn the_player_who_submitted_wins_once_the_limit_passes() {
    let mut state = sideboarding();
    submit(&mut state, BOB);

    state.enforce_sideboarding_limit(AFTER_DEADLINE, LATER_DEADLINE);

    assert!(won_by(&state, BOB));
    assert_eq!(state.status(), MatchStatus::Finished);
}

#[test]
fn a_chooser_who_never_picks_loses_once_the_limit_passes() {
    let mut state = sideboarding();
    submit(&mut state, ALICE);
    submit(&mut state, BOB);

    state.enforce_sideboarding_limit(AFTER_DEADLINE, LATER_DEADLINE);

    assert!(won_by(&state, BOB));
}

#[test]
fn nobody_wins_when_both_players_still_owe_a_choice() {
    let mut state = sideboarding();

    state.enforce_sideboarding_limit(AFTER_DEADLINE, LATER_DEADLINE);

    assert_eq!(state.outcome, None);
    assert_eq!(state.status(), MatchStatus::Sideboarding);
}

#[test]
fn nothing_happens_before_the_deadline() {
    let mut state = sideboarding();
    submit(&mut state, BOB);

    state.enforce_sideboarding_limit(DEADLINE, LATER_DEADLINE);

    assert_eq!(state.outcome, None);
}

#[test]
fn the_next_game_clears_the_deadline() {
    let mut state = sideboarding();
    submit(&mut state, ALICE);
    submit(&mut state, BOB);
    state.choose_play_or_draw(ALICE, PlayOrDraw::Play).unwrap();

    state.begin_game("game-2");

    assert_eq!(state.sideboarding_deadline, None);
}

#[test]
fn a_row_saved_without_a_deadline_reads_as_none() {
    let state = sideboarding();
    let mut json = serde_json::to_value(&state).unwrap();
    json.as_object_mut().unwrap().remove("sideboardingDeadline");

    let read: MatchState = serde_json::from_value(json).unwrap();

    assert_eq!(read.sideboarding_deadline, None);
}
