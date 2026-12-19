//! Chord Toolbox: the fourteenth Modern deck (mtgtop8 deck 923567).

use crate::game::card::CardDefinition;

mod creatures;
mod lands;
mod sideboard;
mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(creatures::cards());
    cards.extend(spells::cards());
    cards.extend(sideboard::cards());
    cards
}
