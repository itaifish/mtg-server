use super::env;
use super::style::Styles;
use super::summary::print_anomaly_seeds;
use super::{soak, soak_matchups, RAKDOS_MATCHUPS};

/// Seeds per matchup in the test that runs on every build: 36 games in all.
const SAMPLE_SEEDS_PER_MATCHUP: u64 = 1;
/// The sample seed's games are shorter than those of the first seed.
const SAMPLE_SEED: u64 = 28;
/// Seeds per matchup in the ignored soak: 9000 games in all.
const FULL_SEEDS_PER_MATCHUP: u64 = 250;
const FIRST_SEED: u64 = 1;
/// Seeds per matchup in the ignored Rakdos soak: 3500 games in all.
const RAKDOS_SEEDS_PER_MATCHUP: u64 = 500;

#[test]
fn soak_sample_plays_every_matchup_cleanly() {
    let (summary, _) = soak(SAMPLE_SEED, SAMPLE_SEEDS_PER_MATCHUP, Styles::default());
    println!("{summary}");
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

/// Run with `cargo test --release -- --ignored soak_rakdos --nocapture`.
#[test]
#[ignore = "plays 3500 games; run in release"]
fn soak_rakdos_matchups_play_cleanly() {
    let seeds = env::number_or(env::SEEDS, RAKDOS_SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, reports) = soak_matchups(&RAKDOS_MATCHUPS, first, seeds, env::styles());
    println!("{summary}");
    print_anomaly_seeds(&reports);
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

/// Run with `cargo test --release -- --ignored soak --nocapture`.
#[test]
#[ignore = "plays 9000 games; run in release"]
fn soak_full_plays_every_matchup_cleanly() {
    let seeds = env::number_or(env::SEEDS, FULL_SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, _) = soak(first, seeds, env::styles());
    println!("{summary}");
    assert_eq!(summary.failure_count(), 0, "{summary}");
}
