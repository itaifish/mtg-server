//! Grixis Reanimator: the twenty-first Modern deck (mtgtop8 deck 924938).

use crate::game::card::CardDefinition;

mod creatures;
mod lands;
mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(spells::cards());
    cards.extend(creatures::cards());
    cards
}
