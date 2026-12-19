use super::env;
use super::legal_sets::soak_legal_sets;
use super::BURN_MATCHUPS;

/// Seeds per matchup in the ignored soak: 1560 games over the 39 pairs the
/// Burn deck adds.
const SEEDS_PER_MATCHUP: u64 = 40;
const FIRST_SEED: u64 = 1;
/// Check one step in this many before the seed moves them.
const PERIOD: u32 = 7;

/// Run with `cargo test --release -- --ignored soak_legal_sets_burn
/// --nocapture`.
#[test]
#[ignore = "plays 1560 games in release"]
fn soak_legal_sets_burn_pairs_match_the_action_functions() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let period = env::number_or(env::LEGAL_SETS_PERIOD, PERIOD);
    let report = soak_legal_sets(&BURN_MATCHUPS, first, seeds, env::styles(), period);
    println!("{report}");
    assert_eq!(report.failure_count(), 0, "{report}");
    assert!(report.findings.is_empty(), "{report}");
}
