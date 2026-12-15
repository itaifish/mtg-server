use std::collections::BTreeSet;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::matchup::listed_cards;
use super::sideboarding::sideboarded;
use crate::cards::card_by_name;
use crate::cards::tests_decklists::{BOROS_MAIN, BOROS_SIDEBOARD};
use crate::game::card::CardType;

/// 60 in the Boros and Tron lists, and 28 more in the Affinity list once
/// its stand-ins are in place.
const PLAYABLE_DISTINCT_CARDS: usize = 88;
const SEED: u64 = 3;
const MAIN_SIZE: u32 = 60;
const SIDEBOARD_SIZE: u32 = 15;

fn copies(entries: &[crate::deck::loader::DeckEntry]) -> u32 {
    entries.iter().map(|entry| entry.count).sum()
}

fn names(entries: &[crate::deck::loader::DeckEntry]) -> BTreeSet<&str> {
    entries
        .iter()
        .map(|entry| entry.card_name.as_str())
        .collect()
}

#[test]
fn a_sideboarded_deck_keeps_its_size_and_swaps_sideboard_cards_for_nonlands() {
    let mut rng = ChaCha8Rng::seed_from_u64(SEED);

    let (main, sideboard) = sideboarded(&mut rng, &BOROS_MAIN, &BOROS_SIDEBOARD);

    assert_eq!(copies(&main), MAIN_SIZE);
    assert_eq!(copies(&sideboard), SIDEBOARD_SIZE);
    let mut changed_to_sideboard = 0;
    let mut changed_to_main = 0;
    for name in names(&main).union(&names(&sideboard)) {
        let count = |entries: &[crate::deck::loader::DeckEntry]| {
            entries
                .iter()
                .find(|entry| entry.card_name == *name)
                .map_or(0, |entry| entry.count)
        };
        let base_main = BOROS_MAIN
            .iter()
            .find(|(card, _)| card == name)
            .map_or(0, |(_, count)| *count);
        let base_sideboard = BOROS_SIDEBOARD
            .iter()
            .find(|(card, _)| card == name)
            .map_or(0, |(_, count)| *count);
        assert_eq!(count(&main) + count(&sideboard), base_main + base_sideboard);
        if count(&main) > base_main {
            changed_to_main += count(&main) - base_main;
            assert!(card_by_name(name)
                .is_some_and(|card| { !card.card_types.contains(&CardType::Land) }));
        }
        if count(&sideboard) > base_sideboard {
            changed_to_sideboard += count(&sideboard) - base_sideboard;
        }
    }
    assert!(changed_to_main > 0);
    assert_eq!(changed_to_main, changed_to_sideboard);
}

#[test]
fn the_same_seed_sideboards_the_same_way() {
    let first = sideboarded(
        &mut ChaCha8Rng::seed_from_u64(SEED),
        &BOROS_MAIN,
        &BOROS_SIDEBOARD,
    );
    let second = sideboarded(
        &mut ChaCha8Rng::seed_from_u64(SEED),
        &BOROS_MAIN,
        &BOROS_SIDEBOARD,
    );
    let third = sideboarded(
        &mut ChaCha8Rng::seed_from_u64(SEED + 1),
        &BOROS_MAIN,
        &BOROS_SIDEBOARD,
    );

    let key = |entries: &[crate::deck::loader::DeckEntry]| {
        entries
            .iter()
            .map(|entry| (entry.card_name.clone(), entry.count))
            .collect::<Vec<_>>()
    };
    assert_eq!(key(&first.0), key(&second.0));
    assert_eq!(key(&first.1), key(&second.1));
    assert_ne!(key(&first.0), key(&third.0));
}

#[test]
fn the_frozen_lists_hold_eighty_eight_distinct_playable_cards() {
    assert_eq!(listed_cards().len(), PLAYABLE_DISTINCT_CARDS);
}
