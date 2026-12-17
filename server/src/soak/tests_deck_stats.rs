use super::coverage::Coverage;
use super::deck_stats::{DeckStats, DeckTally};
use super::env;
use super::matchup::{Deck, Matchup, FIRST_SEAT, SECOND_SEAT};
use super::play_games;
use super::runner::{GameReport, Limits, Outcome};
use super::style::Style;
use super::summary::Summary;
use super::tests_soak_pairings::every_deck_pairing;

const SEEDS_PER_PAIRING: u64 = 20;
const FIRST_SEED: u64 = 1;

fn report(matchup: Matchup, outcome: Outcome, mulligans: [u32; 2]) -> GameReport {
    GameReport {
        matchup,
        seed: FIRST_SEED,
        style: Style::Classic,
        steps: 0,
        turns: 0,
        outcome,
        end: None,
        played_on: false,
        anomalies: vec![],
        coverage: Coverage::default(),
        trail: vec![],
        max_storm_count: 0,
        mulligans,
    }
}

#[test]
fn each_seat_counts_for_its_deck() {
    let matchup = Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::BorosEnergy,
    };
    let mut stats = DeckStats::default();

    stats.add(&report(
        matchup,
        Outcome::Won {
            seat: SECOND_SEAT.into(),
        },
        [2, 0],
    ));
    stats.add(&report(
        matchup,
        Outcome::Won {
            seat: FIRST_SEAT.into(),
        },
        [0, 1],
    ));

    let belcher = DeckTally {
        games: 2,
        wins: 1,
        mulligans: 2,
        kept_seven: 1,
    };
    assert_eq!(stats.of(Deck::LandlessBelcher), belcher);
    assert_eq!(stats.of(Deck::BorosEnergy).mulligans, 1);
    assert_eq!(stats.of(Deck::RubyStorm), DeckTally::default());
}

#[test]
fn a_mirror_counts_both_seats() {
    let matchup = Matchup {
        first: Deck::BorosEnergy,
        second: Deck::BorosEnergy,
    };
    let mut stats = DeckStats::default();

    stats.add(&report(matchup, Outcome::Draw, [1, 0]));

    let boros = stats.of(Deck::BorosEnergy);
    assert_eq!((boros.games, boros.wins, boros.kept_seven), (2, 0, 1));
}

/// Run with `cargo test --release -- --ignored soak_deck_stats --nocapture`.
#[test]
#[ignore = "plays 171 games per seed; run in release"]
fn soak_deck_stats_over_every_pairing() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_PAIRING);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let games: Vec<(Matchup, u64)> = every_deck_pairing()
        .into_iter()
        .flat_map(|matchup| (first..first + seeds).map(move |seed| (matchup, seed)))
        .collect();
    let reports = play_games(&games, env::styles(), Limits::default());
    let mut summary = Summary::default();
    for report in &reports {
        summary.add(report);
    }
    println!("{}", summary.decks);
    assert_eq!(summary.failure_count(), 0, "{summary}");
}
