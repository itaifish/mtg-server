//! Amulet Titan: the tenth Modern deck (mtgtop8 deck 924449).

use crate::game::card::CardDefinition;

mod creatures;
mod lands;
mod permanents;
mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(creatures::cards());
    cards.extend(permanents::cards());
    cards.extend(spells::cards());
    cards
}
