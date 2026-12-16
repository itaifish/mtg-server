use super::env;
use super::summary::print_capped_seeds;
use super::{soak_matchups, CONTROL_MATCHUPS};

/// Seeds per matchup in the ignored soak: 2700 games in all.
const SEEDS_PER_MATCHUP: u64 = 300;
const FIRST_SEED: u64 = 1;

/// Run with `cargo test --release -- --ignored soak_control --nocapture`.
#[test]
#[ignore = "plays 2700 games; run in release"]
fn soak_control_matchups_play_cleanly() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, reports) = soak_matchups(&CONTROL_MATCHUPS, first, seeds, env::style());
    println!("{summary}");
    print_capped_seeds(&reports);
    for report in reports.iter().filter(|report| !report.anomalies.is_empty()) {
        println!(
            "ANOMALY SEED {:?} seed {} step {} turn {}: {:?}",
            report.matchup, report.seed, report.steps, report.turns, report.anomalies
        );
        for action in &report.trail {
            println!("  {action:?}");
        }
    }
    assert_eq!(summary.failure_count(), 0, "{summary}");
}
