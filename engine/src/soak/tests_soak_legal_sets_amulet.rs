use super::env;
use super::legal_sets::{play_checked, soak_legal_sets};
use super::matchup::{Deck, Matchup};
use super::style::Style;
use super::AMULET_MATCHUPS;

/// Seeds per matchup in the ignored soak: 950 games over the 19 pairs the
/// Amulet Titan deck adds.
const SEEDS_PER_MATCHUP: u64 = 50;
const FIRST_SEED: u64 = 1;
/// Check one step in this many before the seed moves them.
const PERIOD: u32 = 7;
const SAMPLE_MATCHUP: Matchup = Matchup {
    first: Deck::AmuletTitan,
    second: Deck::BorosEnergy,
};
/// A seed whose game a debug build checks in seconds, with Amulet Titan
/// casting spells and activating abilities.
const SAMPLE_SEED: u64 = 9;

/// Run with `cargo test --release -- --ignored soak_legal_sets_amulet
/// --nocapture`.
#[test]
#[ignore = "plays 950 games in release"]
fn soak_legal_sets_amulet_pairs_match_the_action_functions() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let period = env::number_or(env::LEGAL_SETS_PERIOD, PERIOD);
    let report = soak_legal_sets(&AMULET_MATCHUPS, first, seeds, env::styles(), period);
    println!("{report}");
    assert_eq!(report.failure_count(), 0, "{report}");
    assert!(report.findings.is_empty(), "{report}");
}

/// One Amulet Titan game on every build, so the deck's spells and
/// abilities pass the legal-set check without the ignored soak.
#[test]
fn an_amulet_titan_game_matches_the_action_functions() {
    let checked = play_checked(SAMPLE_MATCHUP, SAMPLE_SEED, Style::Purposeful, PERIOD);

    assert_eq!(checked.report.failure(), None);
    assert!(checked.findings.is_empty(), "{:?}", checked.findings);
    assert!(checked.tally.casts > 0);
    assert!(checked.tally.abilities > 0);
}
