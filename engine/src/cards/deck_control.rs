//! Azorius Control (Scepter Chant): the fifth Modern deck (mtgtop8 deck
//! 923678).

use crate::game::ability::StaticAbility;
use crate::game::card::CardDefinition;
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::zone::ZoneType;

mod lands;
mod permanents;
mod planeswalkers;
mod spells;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(spells::cards());
    cards.extend(planeswalkers::cards());
    cards.extend(permanents::cards());
    cards
}

/// CR 614.1c: a replacement effect on how this permanent enters.
fn as_enters(modification: EventModification) -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification,
        is_self_replacement: true,
    }
}
