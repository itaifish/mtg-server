use std::env;

use super::style::Style;
use super::{soak, soak_matchups, RAKDOS_MATCHUPS};

/// Seeds per matchup in the test that runs on every build: 125 games in all.
const SAMPLE_SEEDS_PER_MATCHUP: u64 = 5;
/// Seeds per matchup in the ignored soak: 6250 games in all.
const FULL_SEEDS_PER_MATCHUP: u64 = 250;
/// Overrides `FULL_SEEDS_PER_MATCHUP`.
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

#[test]
fn soak_sample_plays_every_matchup_cleanly() {
    let (summary, _) = soak(FIRST_SEED, SAMPLE_SEEDS_PER_MATCHUP, Style::Extended);
    println!("{summary}");
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

/// Run with `cargo test --release -- --ignored soak_rakdos --nocapture`.
#[test]
#[ignore = "plays 3500 games; run in release"]
fn soak_rakdos_matchups_play_cleanly() {
    let seeds = env_or(SEEDS_ENV_VAR, 500);
    let first = env_or(FIRST_SEED_ENV_VAR, FIRST_SEED);
    let (summary, reports) = soak_matchups(&RAKDOS_MATCHUPS, first, seeds, style_from_env());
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

/// Run with `cargo test --release -- --ignored soak --nocapture`.
#[test]
#[ignore = "plays 6250 games; run in release"]
fn soak_full_plays_every_matchup_cleanly() {
    let seeds = env_or(SEEDS_ENV_VAR, FULL_SEEDS_PER_MATCHUP);
    let first = env_or(FIRST_SEED_ENV_VAR, FIRST_SEED);
    let (summary, _) = soak(first, seeds, style_from_env());
    println!("{summary}");
    assert_eq!(summary.failure_count(), 0, "{summary}");
}
