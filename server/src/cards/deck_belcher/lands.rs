//! The land faces of the modal double-faced cards. CR 712.12: a player
//! plays the back face as a land in place of casting the front face.

use super::super::builders::on_battlefield;
use super::super::deck_affinity::pay_life_or_tapped;
use crate::game::ability::{Abilities, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::ManaType;
use crate::game::zone::ZoneType;

const LAND_FACE_LIFE: u32 = 3;

#[derive(Clone, Copy)]
pub(super) enum LandEntry {
    PayLifeOrTapped,
    Tapped,
}

pub(super) fn land_face(
    name: &str,
    oracle_id: &str,
    rules_text: &str,
    entry: LandEntry,
    mana_types: &[ManaType],
) -> CardDefinition {
    let entry = match entry {
        LandEntry::PayLifeOrTapped => pay_life_or_tapped(LAND_FACE_LIFE),
        LandEntry::Tapped => enters_tapped(),
    };
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        rules_text: rules_text.into(),
        abilities: Abilities {
            activated: on_battlefield(
                mana_types
                    .iter()
                    .map(|mana_type| ActivatedAbility::tap_for(*mana_type))
                    .collect(),
            ),
            static_abilities: on_battlefield(vec![entry]),
            ..Default::default()
        },
        modal: true,
        ..Default::default()
    }
}

/// CR 614.1c: "This land enters tapped."
fn enters_tapped() -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersTapped,
        is_self_replacement: true,
    }
}

/// CR 712.1: the front face of a modal double-faced card with `back` as its
/// land face.
pub(super) fn with_land_face(front: CardDefinition, back: CardDefinition) -> CardDefinition {
    CardDefinition {
        back_face: Some(Box::new(back)),
        modal: true,
        ..front
    }
}
