use std::env;

use super::style::Style;
use super::{soak_matchups, CONTROL_MATCHUPS};

/// Seeds per matchup in the ignored soak: 2700 games in all.
const SEEDS_PER_MATCHUP: u64 = 300;
/// Overrides `SEEDS_PER_MATCHUP`.
const SEEDS_ENV_VAR: &str = "MTG_SOAK_SEEDS";
/// Overrides the first seed of the ignored soak.
const FIRST_SEED_ENV_VAR: &str = "MTG_SOAK_FIRST_SEED";
const FIRST_SEED: u64 = 1;
/// Set to `classic` to play the frozen lists with the bot of the first soak.
const STYLE_ENV_VAR: &str = "MTG_SOAK_STYLE";
const CLASSIC_STYLE: &str = "classic";

fn env_or(name: &str, default: u64) -> u64 {
    env::var(name)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}

fn style_from_env() -> Style {
    match env::var(STYLE_ENV_VAR).as_deref() {
        Ok(CLASSIC_STYLE) => Style::Classic,
        _ => Style::Extended,
    }
}

/// Run with `cargo test --release -- --ignored soak_control --nocapture`.
#[test]
#[ignore = "plays 2700 games; run in release"]
fn soak_control_matchups_play_cleanly() {
    let seeds = env_or(SEEDS_ENV_VAR, SEEDS_PER_MATCHUP);
    let first = env_or(FIRST_SEED_ENV_VAR, FIRST_SEED);
    let (summary, reports) = soak_matchups(&CONTROL_MATCHUPS, first, seeds, style_from_env());
    println!("{summary}");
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
