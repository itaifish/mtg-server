use std::collections::BTreeSet;

use super::matchup::{
    every_deck_pair, listed_cards, matchups_with_earlier, Deck, Matchup, MATCHUPS,
};
use crate::cards::tests_decklists::PRESET_DECKS;

const OPENING_DECKS: usize = 6;

fn every_deck() -> Vec<Deck> {
    let mut decks: Vec<Deck> = every_deck_pair()
        .into_iter()
        .map(|pair| pair.first)
        .collect();
    decks.dedup();
    decks
}

#[test]
fn every_preset_deck_is_a_soak_deck_and_every_soak_deck_is_a_preset() {
    let presets: BTreeSet<&str> = PRESET_DECKS.iter().map(|deck| deck.id).collect();
    let decks: BTreeSet<&str> = every_deck().into_iter().map(Deck::preset_id).collect();
    assert_eq!(decks, presets);
}

#[test]
fn a_deck_plays_each_earlier_deck_from_both_seats_then_the_mirror() {
    let decks = every_deck();
    for (index, deck) in decks.iter().copied().enumerate() {
        let matchups = matchups_with_earlier(deck);
        assert_eq!(matchups.len(), 2 * index + 1, "{deck:?}");
        assert_eq!(
            matchups.last(),
            Some(&Matchup {
                first: deck,
                second: deck
            })
        );
        for earlier in &decks[..index] {
            assert!(matchups.contains(&Matchup {
                first: deck,
                second: *earlier
            }));
            assert!(matchups.contains(&Matchup {
                first: *earlier,
                second: deck
            }));
        }
    }
}

#[test]
fn the_opening_matchups_are_every_pairing_of_the_first_six_decks() {
    let opening: BTreeSet<Matchup> = MATCHUPS.iter().copied().collect();
    let expected: BTreeSet<Matchup> = every_deck_pair()
        .into_iter()
        .filter(|pair| {
            let first_six = &every_deck()[..OPENING_DECKS];
            first_six.contains(&pair.first) && first_six.contains(&pair.second)
        })
        .collect();
    assert_eq!(MATCHUPS.len(), OPENING_DECKS * OPENING_DECKS);
    assert_eq!(opening, expected);
}

#[test]
fn the_listed_cards_are_the_cards_of_every_preset() {
    let presets: BTreeSet<&str> = PRESET_DECKS
        .iter()
        .flat_map(|deck| deck.main.iter().chain(&deck.sideboard))
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(listed_cards(), presets);
}
