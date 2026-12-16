//! Dimir Control: the eighth Modern deck (mtgtop8 deck 924234).

use crate::game::card::CardDefinition;

mod creatures;
mod lands;
mod spells;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(creatures::cards());
    cards.extend(spells::cards());
    cards
}
