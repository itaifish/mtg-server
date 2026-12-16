//! What counts as a game that still moves toward its end.

use super::matchup::{Deck, Matchup};
use super::runner::{
    past_the_cap, play, play_traced, EndCause, Limits, Lows, Outcome, PastTheCap, PLAY_ON_TURNS,
    STALLED_TURNS, TURN_CAP,
};
use super::style::Style;

const TRON_MIRROR: Matchup = Matchup {
    first: Deck::EldraziTron,
    second: Deck::EldraziTron,
};
const SEED: u64 = 2785;
const SHORT_TURN_CAP: u32 = 5;
const BOROS_MIRROR: Matchup = Matchup {
    first: Deck::BorosEnergy,
    second: Deck::BorosEnergy,
};
/// A Boros mirror that ends with a player at 0 life.
const FINISHED_SEED: u64 = 11;

#[test]
fn a_player_closer_to_losing_than_ever_is_progress() {
    let mut lows = Lows::of(&[(20, 53, 0), (20, 53, 0)]);

    assert!(lows.lower(&[(20, 52, 0), (20, 53, 0)]));
    assert!(lows.lower(&[(20, 52, 0), (17, 53, 0)]));
    assert!(lows.lower(&[(20, 52, 1), (17, 53, 0)]));
    assert!(!lows.lower(&[(20, 52, 1), (17, 53, 0)]));
}

/// Lifelink and Day's Undoing move a game away from its end.
#[test]
fn life_gained_and_a_library_filled_again_are_not_progress() {
    let mut lows = Lows::of(&[(20, 53, 0), (20, 53, 0)]);
    assert!(lows.lower(&[(12, 30, 0), (20, 53, 0)]));

    assert!(!lows.lower(&[(18, 45, 0), (26, 60, 0)]));
    assert!(!lows.lower(&[(12, 30, 0), (20, 53, 0)]));
    assert!(lows.lower(&[(18, 29, 0), (20, 53, 0)]));
}

#[test]
fn a_game_past_its_turn_limit_is_capped_while_it_makes_progress() {
    let limits = Limits {
        turns: SHORT_TURN_CAP,
        ..Default::default()
    };

    let report = play_traced(TRON_MIRROR, SEED, Style::Classic, limits, None);

    assert_eq!(report.outcome, Outcome::Capped);
    assert_eq!(report.turns, SHORT_TURN_CAP + 1);
    assert!(!report.played_on);
    assert_eq!(report.end, None);
}

#[test]
fn a_finished_game_reports_what_the_loser_lost_by() {
    let report = play(BOROS_MIRROR, FINISHED_SEED, Style::Classic, None);

    assert!(matches!(report.outcome, Outcome::Won { .. }));
    assert_eq!(report.end, Some(EndCause::Life));
}

#[test]
fn a_game_past_the_cap_is_played_on_while_no_player_comes_closer_to_losing() {
    let first_turn_past = TURN_CAP + 1;
    let last_turn_played_on = TURN_CAP + PLAY_ON_TURNS;
    let quiet_since = first_turn_past - STALLED_TURNS - 1;

    assert_eq!(
        past_the_cap(first_turn_past, TURN_CAP, quiet_since + 1),
        PastTheCap::Capped
    );
    assert_eq!(
        past_the_cap(first_turn_past, TURN_CAP, quiet_since),
        PastTheCap::PlayedOn
    );
    assert_eq!(
        past_the_cap(last_turn_played_on, TURN_CAP, quiet_since),
        PastTheCap::PlayedOn
    );
    assert_eq!(
        past_the_cap(last_turn_played_on, TURN_CAP, last_turn_played_on - 1),
        PastTheCap::Capped
    );
    assert_eq!(
        past_the_cap(last_turn_played_on + 1, TURN_CAP, quiet_since),
        PastTheCap::Stalled
    );
}
