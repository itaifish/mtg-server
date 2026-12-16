//! Replays the games that reach the turn cap with a far later cap, to see
//! what ends them.

use std::collections::BTreeMap;

use super::env;
use super::matchup::Matchup;
use super::runner::{EndCause, Limits, Outcome};
use super::{play_games, soak_matchups, CONTROL_MATCHUPS};

const SEEDS_PER_MATCHUP: u64 = 300;
const FIRST_SEED: u64 = 1;
/// A deck of 60 cards is drawn out in about 110 turns, and the cards that
/// shuffle a graveyard into a library run out, so a game that still has no
/// winner here is not going to have one.
const LONG_TURN_CAP: u32 = 400;

/// A matchup and what its losing player lost by.
type Ending = (Matchup, Option<EndCause>);
type SeedAndTurn = (u64, u32);

/// Run with `cargo test --release -- --ignored soak_capped --nocapture`.
#[test]
#[ignore = "plays 2700 games and replays the capped ones; run in release"]
fn soak_capped_games_end_when_they_are_played_on() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let styles = env::styles();
    let (summary, reports) = soak_matchups(&CONTROL_MATCHUPS, first, seeds, styles);
    let capped: Vec<(Matchup, u64)> = reports
        .iter()
        .filter(|report| report.outcome == Outcome::Capped)
        .map(|report| (report.matchup, report.seed))
        .collect();
    let limits = Limits {
        turns: LONG_TURN_CAP,
        ..Default::default()
    };
    let replayed = play_games(&capped, styles, limits);

    let mut ends: BTreeMap<Ending, Vec<SeedAndTurn>> = BTreeMap::new();
    for report in &replayed {
        ends.entry((report.matchup, report.end))
            .or_default()
            .push((report.seed, report.turns));
    }
    println!("{summary}");
    println!(
        "{} of {} games reached the turn cap",
        capped.len(),
        reports.len()
    );
    for ((matchup, end), games) in &ends {
        println!(
            "LONG {} vs {}: {} games end by {end:?}, (seed, turn) {games:?}",
            matchup.first.name(),
            matchup.second.name(),
            games.len()
        );
    }
    let unfinished: Vec<_> = replayed
        .iter()
        .filter(|report| !matches!(report.outcome, Outcome::Won { .. } | Outcome::Draw))
        .map(|report| (report.matchup, report.seed, &report.outcome))
        .collect();
    assert_eq!(summary.failure_count(), 0, "{summary}");
    assert!(unfinished.is_empty(), "{unfinished:?}");
}
