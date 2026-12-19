//! Amulet Titan: the tenth Modern deck (mtgtop8 deck 924449).

use crate::game::card::CardDefinition;

mod creatures;
mod lands;
mod permanents;
mod spells;
mod texts;

#[cfg(test)]
mod tests_bounce_line;
#[cfg(test)]
mod tests_copy_tapped;
#[cfg(test)]
mod tests_mirrorpool_targets;
#[cfg(test)]
mod tests_simultaneous_entry;
#[cfg(test)]
mod tests_support;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(creatures::cards());
    cards.extend(permanents::cards());
    cards.extend(spells::cards());
    cards
}
