//! Izzet Prowess: the sixth Modern deck (mtgtop8 deck 922813).

use crate::game::card::CardDefinition;

mod creatures;
mod cutter;
mod spells;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(creatures::cards());
    cards.extend(cutter::cards());
    cards.extend(spells::cards());
    cards
}
