use super::legal_sets::{play_checked, Tally};
use super::matchup::{Deck, Matchup};
use super::spread;
use super::style::Style;

const SAMPLE_PERIOD: u32 = 7;
/// The seed of each pairing but the Tron mirror. The check costs more on
/// some states than on others, and these seeds play games that a debug
/// build checks in seconds.
const SAMPLE_SEED: u64 = 3;
const TRON_MIRROR_SEED: u64 = 1;

/// The decks that put planeswalkers on the battlefield.
const WIDE: [Deck; 3] = [Deck::BorosEnergy, Deck::AzoriusControl, Deck::EldraziTron];

fn seed_of(matchup: Matchup) -> u64 {
    if matchup.first == Deck::EldraziTron && matchup.second == Deck::EldraziTron {
        TRON_MIRROR_SEED
    } else {
        SAMPLE_SEED
    }
}

#[test]
fn the_attack_checks_cover_each_attack_target_and_attacker() {
    let games: Vec<(Matchup, u64)> = WIDE
        .into_iter()
        .flat_map(|first| {
            WIDE.into_iter()
                .map(move |second| Matchup { first, second })
        })
        .map(|matchup| (matchup, seed_of(matchup)))
        .collect();

    let checked = spread(&games, |matchup, seed| {
        play_checked(matchup, seed, Style::Purposeful, SAMPLE_PERIOD)
    });

    let mut tally = Tally::default();
    for game in checked {
        let report = &game.report;
        assert_eq!(
            report.failure(),
            None,
            "{:?} seed {}",
            report.matchup,
            report.seed
        );
        assert!(game.findings.is_empty(), "{:?}", game.findings);
        tally += game.tally;
    }
    assert!(tally.declarations > 0);
    assert!(tally.listed_attackers > 0);
    assert!(tally.unlisted_attackers > 0);
    assert!(tally.attack_targets > 0);
}
