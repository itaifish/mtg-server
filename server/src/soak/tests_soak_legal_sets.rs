use super::env;
use super::legal_sets::soak_legal_sets;
use super::matchup::{every_deck_pair, Deck, Matchup};
use super::style::Styles;

/// Seeds per matchup in the ignored soak: 20000 games over the 100 ordered
/// pairs of the ten decks.
const SEEDS_PER_MATCHUP: u64 = 200;
const FIRST_SEED: u64 = 1;
/// Check one step in this many before the seed moves them.
const PERIOD: u32 = 7;
/// Ten decks in both seats.
const DECK_PAIRS: usize = 100;

/// Run with `MTG_SOAK_SEEDS=200 cargo test --release -- --ignored
/// soak_legal_sets --nocapture`.
#[test]
#[ignore = "plays 20000 games in release"]
fn soak_legal_sets_match_the_action_functions() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let period = env::number_or(env::LEGAL_SETS_PERIOD, PERIOD);
    let report = soak_legal_sets(&every_deck_pair(), first, seeds, env::styles(), period);
    println!("{report}");
    assert_eq!(report.failure_count(), 0, "{report}");
    assert!(report.findings.is_empty(), "{report}");
}

#[test]
fn the_default_styles_are_mixed() {
    assert_eq!(Styles::default(), Styles::Mixed);
}

#[test]
fn the_soak_pairs_every_deck_with_every_deck() {
    let pairs = every_deck_pair();

    assert_eq!(pairs.len(), DECK_PAIRS);
    for deck in [
        Deck::EsperBlink,
        Deck::DimirControl,
        Deck::RubyStorm,
        Deck::AmuletTitan,
    ] {
        let mirror = Matchup {
            first: deck,
            second: deck,
        };
        assert!(pairs.contains(&mirror), "{deck:?}");
        assert!(
            pairs
                .iter()
                .any(|pair| pair.first == Deck::BorosEnergy && pair.second == deck),
            "{deck:?}"
        );
    }
}
