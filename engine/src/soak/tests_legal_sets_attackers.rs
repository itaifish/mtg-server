use super::legal_sets::{play_checked, Tally};
use super::matchup::{Deck, Matchup};
use super::spread;
use super::style::Style;

const SAMPLE_PERIOD: u32 = 7;

/// The decks that put planeswalkers on the battlefield.
const WIDE: [Deck; 3] = [Deck::BorosEnergy, Deck::AzoriusControl, Deck::EldraziTron];

/// The seed of each pairing of `WIDE`. The check costs more on some states
/// than on others, and these seeds play games that a debug build checks in
/// seconds.
const SAMPLE_SEEDS: [(Deck, Deck, u64); 9] = [
    (Deck::BorosEnergy, Deck::BorosEnergy, 20),
    (Deck::BorosEnergy, Deck::AzoriusControl, 15),
    (Deck::BorosEnergy, Deck::EldraziTron, 19),
    (Deck::AzoriusControl, Deck::BorosEnergy, 20),
    (Deck::AzoriusControl, Deck::AzoriusControl, 18),
    (Deck::AzoriusControl, Deck::EldraziTron, 10),
    (Deck::EldraziTron, Deck::BorosEnergy, 12),
    (Deck::EldraziTron, Deck::AzoriusControl, 20),
    (Deck::EldraziTron, Deck::EldraziTron, 20),
];

#[test]
fn the_attack_checks_cover_each_attack_target_and_attacker() {
    let games: Vec<(Matchup, u64)> = SAMPLE_SEEDS
        .into_iter()
        .map(|(first, second, seed)| (Matchup { first, second }, seed))
        .collect();
    for first in WIDE {
        for second in WIDE {
            let matchup = Matchup { first, second };
            assert!(games.iter().any(|(sampled, _)| *sampled == matchup));
        }
    }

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
