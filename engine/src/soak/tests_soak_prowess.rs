use super::env;
use super::summary::{print_anomaly_seeds, print_capped_seeds};
use super::{soak_matchups, PROWESS_MATCHUPS};

/// Seeds per matchup in the ignored soak: 2750 games in all.
const SEEDS_PER_MATCHUP: u64 = 250;
const FIRST_SEED: u64 = 1;

/// Run with `cargo test --release -- --ignored soak_prowess --nocapture`.
#[test]
#[ignore = "plays 2750 games; run in release"]
fn soak_prowess_matchups_play_cleanly() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, reports) = soak_matchups(&PROWESS_MATCHUPS, first, seeds, env::styles());
    println!("{summary}");
    print_capped_seeds(&reports);
    print_anomaly_seeds(&reports);
    assert_eq!(summary.failure_count(), 0, "{summary}");
}
