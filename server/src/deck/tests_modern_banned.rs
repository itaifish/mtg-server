use std::collections::HashSet;

use super::modern_banned::MODERN_BANNED;
use crate::cards::tests_decklists::{BOROS_MAIN, BOROS_SIDEBOARD, TRON_MAIN, TRON_SIDEBOARD};

#[test]
fn every_banned_name_is_unique() {
    let unique: HashSet<&str> = MODERN_BANNED.iter().copied().collect();

    assert_eq!(unique.len(), MODERN_BANNED.len());
}

#[test]
fn banned_names_are_sorted() {
    let mut sorted = MODERN_BANNED;
    sorted.sort_unstable();

    assert_eq!(sorted, MODERN_BANNED);
}

#[test]
fn no_preset_card_is_banned() {
    let preset_cards = BOROS_MAIN
        .iter()
        .chain(BOROS_SIDEBOARD.iter())
        .chain(TRON_MAIN.iter())
        .chain(TRON_SIDEBOARD.iter())
        .map(|(name, _)| *name);

    for name in preset_cards {
        assert!(!MODERN_BANNED.contains(&name), "{name}");
    }
}
