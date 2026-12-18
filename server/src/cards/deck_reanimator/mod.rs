//! Instant Reanimator: the twelfth Modern deck (mtgtop8 deck 924447).

use crate::game::card::CardDefinition;

mod creatures;
mod lands;
mod planeswalkers;
pub(super) mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(creatures::cards());
    cards.extend(spells::cards());
    cards.extend(planeswalkers::cards());
    cards
}
