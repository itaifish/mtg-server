//! Landless Belcher: the eighteenth Modern deck (mtgtop8 deck 923687).

use crate::game::card::CardDefinition;

mod artifacts;
mod creatures;
mod lands;
mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(creatures::cards());
    cards.extend(artifacts::cards());
    cards.extend(spells::cards());
    cards
}
