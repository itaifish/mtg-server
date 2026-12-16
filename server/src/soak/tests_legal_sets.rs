//! Unit tests for the legal-set check, on small games.

use super::legal_sets::{play_checked, soak_legal_sets, Disagreement};
use super::matchup::{Deck, Matchup};
use super::style::{Style, Styles};

const FIRST_SEED: u64 = 1;
const SAMPLE_SEEDS: u64 = 4;
const EVERY_STEP: u32 = 1;
const SAMPLE_PERIOD: u32 = 7;

/// One game of each deck pairing that the other tests do not play.
const SAMPLE_MATCHUPS: [Matchup; 3] = [
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::DimirControl,
    },
];

fn disagreements(style: Style) -> Vec<Disagreement> {
    let mut found = vec![];
    for matchup in &SAMPLE_MATCHUPS {
        let checked = play_checked(*matchup, FIRST_SEED, style, SAMPLE_PERIOD);
        found.extend(
            checked
                .findings
                .into_iter()
                .map(|finding| finding.disagreement),
        );
    }
    found
}

#[test]
fn the_target_checks_find_no_disagreement_in_sample() {
    for style in [Style::Classic, Style::Extended, Style::Purposeful] {
        assert_eq!(disagreements(style), vec![], "{style:?}");
    }
}

#[test]
fn a_checked_game_tallies_what_it_checked() {
    let checked = play_checked(
        Matchup {
            first: Deck::BorosEnergy,
            second: Deck::EldraziTron,
        },
        FIRST_SEED,
        Style::Purposeful,
        EVERY_STEP,
    );

    assert_eq!(checked.report.failure(), None);
    assert!(checked.tally.states > 0);
    assert!(checked.tally.casts > 0);
    assert!(checked.tally.listed_targets > 0);
    assert!(checked.tally.unlisted_targets > 0);
    assert!(checked.tally.filled_pools + checked.tally.unpaid > 0);
}

#[test]
fn a_soak_report_counts_every_game_it_checked() {
    let report = soak_legal_sets(
        &[Matchup {
            first: Deck::DimirControl,
            second: Deck::DimirControl,
        }],
        FIRST_SEED,
        SAMPLE_SEEDS,
        Styles::Mixed,
        SAMPLE_PERIOD,
    );

    assert_eq!(report.failure_count(), 0, "{report}");
    assert!(report.tally.states > 0);
    assert!(report.tally.listed_targets > 0);
    assert!(report.tally.unlisted_targets > 0);
}

/// Prismatic Ending has an X cost and a nonland permanent target. A
/// Sanctum Prelate can forbid the mana value that X gives, so the check
/// has to try an X that the engine accepts.
#[test]
fn a_listed_target_of_an_x_spell_survives_a_mana_value_prohibition() {
    let checked = play_checked(
        Matchup {
            first: Deck::AzoriusControl,
            second: Deck::RakdosDelirium,
        },
        174,
        Style::Extended,
        SAMPLE_PERIOD,
    );

    assert_eq!(checked.report.failure(), None);
    assert_eq!(checked.findings.len(), 0, "{:?}", checked.findings);
    assert!(checked.tally.filled_pools > 0);
}
