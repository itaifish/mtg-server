//! A soak with no named style plays every third seed with the extended
//! style, which takes the lines the purposeful bot seldom takes.

use super::runner::play;
use super::style::{Style, Styles, EXTENDED_SEED_PERIOD};
use super::{soak_matchups, Matchup, MATCHUPS};

const FIRST_SEED: u64 = 34;
const SEEDS: u64 = 6;
const MATCHUP: Matchup = MATCHUPS[0];
const THIRD: usize = 2;

#[test]
fn a_mixed_soak_plays_every_third_seed_with_the_extended_style() {
    let styles: Vec<Style> = (FIRST_SEED..FIRST_SEED + SEEDS)
        .map(|seed| Styles::Mixed.of_seed(seed))
        .collect();

    let (purposeful, extended) = (Style::Purposeful, Style::Extended);
    assert_eq!(
        styles,
        [purposeful, purposeful, extended, purposeful, purposeful, extended]
    );
}

#[test]
fn a_named_style_plays_every_seed() {
    for style in [Style::Classic, Style::Extended, Style::Purposeful] {
        for seed in FIRST_SEED..FIRST_SEED + SEEDS {
            assert_eq!(Styles::Only(style).of_seed(seed), style);
        }
    }
}

#[test]
fn a_soak_is_mixed_unless_a_style_is_named() {
    assert_eq!(Styles::default(), Styles::Mixed);
    assert_eq!(Styles::named("mixed"), Some(Styles::Mixed));
    assert_eq!(
        Styles::named("extended"),
        Some(Styles::Only(Style::Extended))
    );
    assert_eq!(Styles::named("no such style"), None);
}

// The third seed of a mixed soak is the game that a replay of the seed
// with the extended style plays.
#[test]
fn a_mixed_soak_plays_its_third_seed_as_the_extended_style_does() {
    let (summary, reports) =
        soak_matchups(&[MATCHUP], FIRST_SEED, EXTENDED_SEED_PERIOD, Styles::Mixed);

    assert_eq!(summary.failure_count(), 0, "{summary}");
    let styles: Vec<Style> = reports.iter().map(|report| report.style).collect();
    assert_eq!(
        styles,
        [Style::Purposeful, Style::Purposeful, Style::Extended]
    );
    let third = &reports[THIRD];
    let extended = play(MATCHUP, third.seed, Style::Extended, None);
    assert_eq!(
        (extended.steps, &extended.outcome, &extended.coverage),
        (third.steps, &third.outcome, &third.coverage)
    );
}
