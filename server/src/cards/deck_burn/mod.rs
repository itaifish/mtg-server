//! Burn: the twentieth Modern deck (mtgtop8 deck 924748).

use crate::game::card::CardDefinition;

mod creatures;
mod permanents;
mod sideboard;
mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(spells::cards());
    cards.extend(creatures::cards());
    cards.extend(permanents::cards());
    cards.extend(sideboard::cards());
    cards
}
