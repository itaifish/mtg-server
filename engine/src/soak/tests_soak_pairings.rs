use std::collections::BTreeMap;

use super::env;
use super::matchup::{every_deck_pair, Deck, Matchup};
use super::play_games;
use super::runner::Limits;
use super::summary::{print_anomaly_seeds, print_capped_seeds, Summary};

const FIRST_SEED: u64 = 1;
const SHORT_TURN_CAP: u32 = 6;
const SEAT_IMBALANCE: usize = 1;

fn decks() -> Vec<Deck> {
    every_deck_pair()
        .into_iter()
        .filter(|pair| pair.first == pair.second)
        .map(|pair| pair.first)
        .collect()
}

pub(super) fn every_deck_pairing() -> Vec<Matchup> {
    let decks = decks();
    decks
        .iter()
        .enumerate()
        .flat_map(|(earlier, first)| {
            decks[earlier..]
                .iter()
                .enumerate()
                .map(move |(offset, second)| {
                    let later = earlier + offset;
                    let (first, second) = if (earlier + later) % 2 == 1 {
                        (*first, *second)
                    } else {
                        (*second, *first)
                    };
                    Matchup { first, second }
                })
        })
        .collect()
}

#[test]
fn soak_sample_plays_every_deck_pairing_once_cleanly() {
    let games: Vec<(Matchup, u64)> = every_deck_pairing().into_iter().zip(FIRST_SEED..).collect();
    let limits = Limits {
        steps: None,
        turns: SHORT_TURN_CAP,
    };
    let reports = play_games(&games, env::styles(), limits);
    let mut summary = Summary::default();
    for report in &reports {
        summary.add(report);
    }
    println!("{summary}");
    print_capped_seeds(&reports);
    print_anomaly_seeds(&reports);
    assert_eq!(reports.len(), games.len());
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

#[test]
fn the_pairings_hold_every_unordered_pair_of_decks_once() {
    let decks = decks();
    let pairings = every_deck_pairing();
    let mut seen: BTreeMap<(Deck, Deck), usize> = BTreeMap::new();
    for pairing in &pairings {
        let key = (
            pairing.first.min(pairing.second),
            pairing.first.max(pairing.second),
        );
        *seen.entry(key).or_default() += 1;
    }

    assert_eq!(pairings.len(), decks.len() * (decks.len() + 1) / 2);
    for (index, earlier) in decks.iter().enumerate() {
        for later in &decks[index..] {
            assert_eq!(
                seen.get(&(*earlier, *later)),
                Some(&1),
                "{earlier:?} {later:?}"
            );
        }
    }
}

#[test]
fn each_deck_plays_about_half_its_pairings_from_each_seat() {
    let pairings = every_deck_pairing();
    for deck in decks() {
        let others = pairings
            .iter()
            .filter(|pairing| pairing.first != pairing.second);
        let first = others
            .clone()
            .filter(|pairing| pairing.first == deck)
            .count();
        let second = others.filter(|pairing| pairing.second == deck).count();
        assert!(
            first.abs_diff(second) <= SEAT_IMBALANCE,
            "{deck:?}: {first} and {second}"
        );
    }
}
