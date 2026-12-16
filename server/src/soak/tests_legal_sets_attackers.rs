use super::legal_sets::soak_legal_sets;
use super::matchup::{Deck, Matchup};
use super::style::Styles;

const FIRST_SEED: u64 = 1;
const SAMPLE_SEEDS: u64 = 1;
const EVERY_STEP: u32 = 1;

/// The decks that put planeswalkers on the battlefield.
const WIDE: [Deck; 3] = [Deck::BorosEnergy, Deck::AzoriusControl, Deck::EldraziTron];

#[test]
fn the_attack_checks_cover_each_attack_target_and_attacker() {
    let matchups: Vec<Matchup> = WIDE
        .into_iter()
        .flat_map(|first| {
            WIDE.into_iter()
                .map(move |second| Matchup { first, second })
        })
        .collect();

    let report = soak_legal_sets(
        &matchups,
        FIRST_SEED,
        SAMPLE_SEEDS,
        Styles::Mixed,
        EVERY_STEP,
    );

    assert_eq!(report.failure_count(), 0, "{report}");
    assert!(report.findings.is_empty(), "{report}");
    assert!(report.tally.declarations > 0);
    assert!(report.tally.listed_attackers > 0);
    assert!(report.tally.unlisted_attackers > 0);
    assert!(report.tally.attack_targets > 0);
}
