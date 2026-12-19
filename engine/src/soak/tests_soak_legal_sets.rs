use super::env;
use super::legal_sets::soak_legal_sets;
use super::matchup::{every_deck_pair, Deck, Matchup};
use super::style::Styles;

/// Seeds per matchup in the ignored soak, for each ordered pair of decks.
const SEEDS_PER_MATCHUP: u64 = 200;
/// The games the ignored soak plays: 529 ordered pairs of the twenty-three
/// decks, times the seeds. A test checks this against the deck list.
const SOAK_GAMES: u64 = 105_800;
const FIRST_SEED: u64 = 1;
/// Check one step in this many before the seed moves them.
const PERIOD: u32 = 7;

/// Run with `MTG_SOAK_SEEDS=200 cargo test --release -- --ignored
/// soak_legal_sets --nocapture`.
#[test]
#[ignore = "plays 105800 games in release"]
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
    let decks: Vec<Deck> = pairs
        .iter()
        .filter(|pair| pair.first == pair.second)
        .map(|pair| pair.first)
        .collect();

    assert_eq!(pairs.len(), decks.len() * decks.len());
    for first in &decks {
        for second in &decks {
            let pair = Matchup {
                first: *first,
                second: *second,
            };
            assert!(pairs.contains(&pair), "{pair:?}");
        }
    }
    for deck in [
        Deck::AmuletTitan,
        Deck::LivingEnd,
        Deck::InstantReanimator,
        Deck::DomainZoo,
        Deck::ChordToolbox,
        Deck::EsperControl,
        Deck::BorosPonza,
        Deck::AllosaurusCombo,
        Deck::LandlessBelcher,
        Deck::GruulValakut,
        Deck::Burn,
        Deck::GrixisReanimator,
        Deck::EldraziAggro,
        Deck::EsperGoryos,
    ] {
        assert!(decks.contains(&deck), "{deck:?}");
    }
    let games = SEEDS_PER_MATCHUP * u64::try_from(pairs.len()).unwrap();
    assert_eq!(games, SOAK_GAMES);
}
