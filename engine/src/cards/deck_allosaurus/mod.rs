//! Allosaurus Combo: the seventeenth Modern deck (mtgtop8 deck 924328).

use crate::game::card::CardDefinition;

mod creatures;
mod sideboard;
mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(creatures::cards());
    cards.extend(spells::cards());
    cards.extend(sideboard::cards());
    cards
}
