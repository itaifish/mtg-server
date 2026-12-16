use std::collections::HashMap;
use std::sync::LazyLock;

use super::{
    basics, boros_energy, creatures, deck_affinity, deck_boros, deck_control, deck_rakdos,
    deck_tron, lands, lifegain, spells, starter,
};
use crate::game::card::CardDefinition;

pub(super) const CARD_SETS: [fn() -> Vec<CardDefinition>; 12] = [
    basics::cards,
    starter::cards,
    lifegain::cards,
    boros_energy::cards,
    deck_boros::cards,
    deck_tron::cards,
    deck_affinity::cards,
    deck_rakdos::cards,
    deck_control::cards,
    creatures::cards,
    spells::cards,
    lands::cards,
];

pub(super) fn all_cards() -> Vec<CardDefinition> {
    CARD_SETS.iter().flat_map(|cards| cards()).collect()
}

static REGISTRY: LazyLock<HashMap<String, CardDefinition>> = LazyLock::new(|| {
    all_cards()
        .into_iter()
        .map(|card| (card.name.clone(), card))
        .collect()
});

static ORACLE_REGISTRY: LazyLock<HashMap<String, &'static CardDefinition>> = LazyLock::new(|| {
    REGISTRY
        .values()
        .map(|card| (card.oracle_id.clone(), card))
        .collect()
});

pub fn card_by_name(name: &str) -> Option<&'static CardDefinition> {
    REGISTRY.get(name)
}

pub fn card_by_oracle_id(oracle_id: &str) -> Option<&'static CardDefinition> {
    ORACLE_REGISTRY.get(oracle_id).copied()
}

pub fn all_card_names() -> Vec<&'static str> {
    REGISTRY.keys().map(|name| name.as_str()).collect()
}
