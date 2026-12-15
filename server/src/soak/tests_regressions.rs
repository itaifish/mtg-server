//! Seeds that failed before an engine fix. The bot and the shuffles are
//! seeded, so a seed, a style and the step the failure showed at replay the
//! same actions up to it. Each test replays that prefix, including the
//! failing step, and expects no failure.

use super::matchup::{Deck, Matchup};
use super::runner::{play, Outcome};
use super::style::Style;

const BOROS_MIRROR: Matchup = Matchup {
    first: Deck::BorosEnergy,
    second: Deck::BorosEnergy,
};
const BOROS_FIRST: Matchup = Matchup {
    first: Deck::BorosEnergy,
    second: Deck::EldraziTron,
};
const TRON_FIRST: Matchup = Matchup {
    first: Deck::EldraziTron,
    second: Deck::BorosEnergy,
};

fn replays_cleanly(matchup: Matchup, seed: u64, failing_step: u32) {
    let report = play(matchup, seed, Style::Classic, Some(failing_step));
    assert_eq!(report.failure(), None, "{matchup:?} seed {seed}");
    assert!(
        matches!(report.outcome, Outcome::Stopped | Outcome::Won { .. }),
        "{:?}",
        report.outcome
    );
}

/// CR 502.4: the active player had priority in the untap step of turn 2.
#[test]
fn soak_regression_no_priority_in_the_untap_step() {
    replays_cleanly(BOROS_MIRROR, 1, 33);
}

/// CR 400.1: a Sacred Foundry fetched by Arid Mesa left the library before
/// its "pay 2 life" question, and was in no zone while it waited.
#[test]
fn soak_regression_fetched_shock_land_stays_in_a_zone() {
    replays_cleanly(BOROS_MIRROR, 2, 16);
}

/// CR 608.2n: Galvanic Discharge left the stack before its energy question,
/// and was in no zone while it waited.
#[test]
fn soak_regression_resolving_spell_stays_on_the_stack() {
    replays_cleanly(BOROS_MIRROR, 1, 113);
}

/// Sundering Titan asked for every basic land type in one list, and no
/// answer within its bounds was accepted.
#[test]
fn soak_regression_sundering_titan_asks_one_type_at_a_time() {
    replays_cleanly(BOROS_FIRST, 189, 611);
    replays_cleanly(BOROS_FIRST, 213, 875);
    replays_cleanly(TRON_FIRST, 293, 483);
}
