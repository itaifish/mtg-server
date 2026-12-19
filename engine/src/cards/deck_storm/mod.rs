//! Ruby Storm: the ninth Modern deck (mtgtop8 deck 924454).

use crate::game::card::CardDefinition;

mod lands;
mod permanents;
mod spells;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(permanents::cards());
    cards.extend(spells::cards());
    cards
}
