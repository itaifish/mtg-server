use std::collections::HashMap;
use std::sync::LazyLock;

use super::{
    basics, boros_energy, creatures, deck_affinity, deck_allosaurus, deck_amulet, deck_belcher,
    deck_blink, deck_boros, deck_burn, deck_control, deck_dimir, deck_domain, deck_eldrazi,
    deck_esper, deck_grixis, deck_living_end, deck_ponza, deck_prowess, deck_rakdos,
    deck_reanimator, deck_storm, deck_toolbox, deck_tron, deck_valakut, lands, lifegain, spells,
    starter,
};
use crate::game::card::CardDefinition;

pub(super) const CARD_SETS: [fn() -> Vec<CardDefinition>; 29] = [
    basics::cards,
    starter::cards,
    lifegain::cards,
    boros_energy::cards,
    deck_boros::cards,
    deck_tron::cards,
    deck_affinity::cards,
    deck_rakdos::cards,
    deck_control::cards,
    deck_prowess::cards,
    deck_blink::cards,
    deck_dimir::cards,
    deck_storm::cards,
    deck_amulet::cards,
    deck_living_end::cards,
    deck_reanimator::cards,
    deck_domain::cards,
    deck_toolbox::cards,
    deck_esper::cards,
    deck_ponza::cards,
    deck_allosaurus::cards,
    deck_belcher::cards,
    deck_valakut::cards,
    deck_burn::cards,
    deck_grixis::cards,
    deck_eldrazi::cards,
    creatures::cards,
    spells::cards,
    lands::cards,
];

pub(super) fn all_cards() -> Vec<CardDefinition> {
    CARD_SETS.iter().flat_map(|cards| cards()).collect()
}

/// What became of a card name that a stored game may still hold.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "no card has been renamed or removed yet")
)]
pub(crate) enum Retirement {
    /// The registry has the card under this name now.
    RenamedTo(&'static str),
    /// The card left the registry with this definition.
    Removed(fn() -> CardDefinition),
}

pub(crate) struct RetiredName {
    pub name: &'static str,
    pub retirement: Retirement,
}

/// The names that left the registry. A game stored by name holds the name
/// it was saved with, and no stored game is ever rewritten, so an entry
/// stays here for good.
///
/// Rules for an entry:
/// - `name` is not the name of a registry card or of a back face.
/// - `RenamedTo` names a registry card. When that card is renamed again,
///   point the older entries at the newest name.
pub(crate) static RETIRED: [RetiredName; 0] = [];

static CARDS: LazyLock<Vec<CardDefinition>> = LazyLock::new(all_cards);

static REGISTRY: LazyLock<HashMap<&'static str, &'static CardDefinition>> = LazyLock::new(|| {
    CARDS
        .iter()
        .map(|card| (card.name.as_str(), card))
        .collect()
});

static ORACLE_REGISTRY: LazyLock<HashMap<&'static str, &'static CardDefinition>> =
    LazyLock::new(|| {
        CARDS
            .iter()
            .map(|card| (card.oracle_id.as_str(), card))
            .collect()
    });

/// Every registry card in the order of `CARD_SETS`, which is the same in
/// every process.
pub(crate) fn registry_cards() -> &'static [CardDefinition] {
    &CARDS
}

pub fn card_by_name(name: &str) -> Option<&'static CardDefinition> {
    REGISTRY.get(name).copied()
}

pub fn card_by_oracle_id(oracle_id: &str) -> Option<&'static CardDefinition> {
    ORACLE_REGISTRY.get(oracle_id).copied()
}

pub fn all_card_names() -> Vec<&'static str> {
    REGISTRY.keys().copied().collect()
}
