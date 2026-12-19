//! Living End: the eleventh Modern deck (mtgtop8 deck 924330).

use crate::game::card::CardDefinition;

mod creatures;
pub(super) mod lands;
pub(super) mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(creatures::cards());
    cards.extend(spells::cards());
    cards
}
