use super::env;
use super::matchup::{every_deck_pair, Deck, Matchup};
use super::soak_matchups;
use super::summary::{print_capped_seeds, print_decked_seeds};

const SEEDS: u64 = 60;
const FIRST_SEED: u64 = 1;
/// Eldrazi Tron wishes for Ensnaring Bridge with Karn, and Azorius Control
/// locks the board with counterspells and sweepers.
const LOCK_DECKS: [Deck; 2] = [Deck::EldraziTron, Deck::AzoriusControl];

fn lock_matchups() -> Vec<Matchup> {
    every_deck_pair()
        .into_iter()
        .filter(|matchup| {
            LOCK_DECKS.contains(&matchup.first) || LOCK_DECKS.contains(&matchup.second)
        })
        .collect()
}

#[test]
fn the_lock_matchups_are_every_ordered_pair_with_a_lock_deck() {
    let matchups = lock_matchups();

    assert!(matchups.contains(&Matchup {
        first: Deck::EldraziTron,
        second: Deck::EldraziTron,
    }));
    assert!(matchups.contains(&Matchup {
        first: Deck::GruulValakut,
        second: Deck::AzoriusControl,
    }));
    assert!(!matchups.contains(&Matchup {
        first: Deck::BorosEnergy,
        second: Deck::GruulValakut,
    }));
}

#[test]
#[ignore = "plays 60 games of every pairing with Eldrazi Tron or Azorius Control; run in release"]
fn soak_lock_matchups_play_cleanly() {
    let seeds = env::number_or(env::SEEDS, SEEDS);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, reports) = soak_matchups(&lock_matchups(), first, seeds, env::styles());
    println!("{summary}");
    print_capped_seeds(&reports);
    print_decked_seeds(&reports);
    assert_eq!(summary.failure_count(), 0, "{summary}");
}
