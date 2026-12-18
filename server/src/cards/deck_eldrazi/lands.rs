use super::super::builders::on_battlefield;
use super::texts::{
    CAVERN_OF_SOULS_ID, CAVERN_OF_SOULS_TEXT, SECLUDED_COURTYARD_ID, SECLUDED_COURTYARD_TEXT,
    UNCLAIMED_TERRITORY_ID, UNCLAIMED_TERRITORY_TEXT,
};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, StaticAbility, COLORS};
use crate::game::card::{CardDefinition, CardType};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::{ChosenTypeRider, ManaProduction, ManaRestriction, ManaType};
use crate::game::zone::ZoneType;

const ONE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        chosen_type_land(
            "Unclaimed Territory",
            UNCLAIMED_TERRITORY_ID,
            UNCLAIMED_TERRITORY_TEXT,
            ChosenTypeRider::None,
        ),
        chosen_type_land(
            "Cavern of Souls",
            CAVERN_OF_SOULS_ID,
            CAVERN_OF_SOULS_TEXT,
            ChosenTypeRider::CantBeCountered,
        ),
        chosen_type_land(
            "Secluded Courtyard",
            SECLUDED_COURTYARD_ID,
            SECLUDED_COURTYARD_TEXT,
            ChosenTypeRider::OrCreatureAbility,
        ),
    ]
}

/// CR 614.1c: "As this land enters, choose a creature type."
fn choose_creature_type() -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::ChooseCreatureType,
        is_self_replacement: true,
    }
}

/// CR 106.6: "{T}: Add {C}." and "{T}: Add one mana of any color. Spend
/// this mana only to cast a creature spell of the chosen type", with what
/// `rider` adds.
fn chosen_type_land(
    name: &str,
    oracle_id: &str,
    text: &str,
    rider: ChosenTypeRider,
) -> CardDefinition {
    let mut abilities = vec![ActivatedAbility::tap_for(ManaType::Colorless)];
    abilities.extend(COLORS.iter().map(|color| {
        ActivatedAbility::mana(
            vec![AbilityCost::TapSelf],
            vec![ManaProduction {
                mana_type: ManaType::from(*color),
                amount: ONE,
                restriction: Some(ManaRestriction::CreatureOfChosenType {
                    creature_type: None,
                    rider,
                }),
            }],
        )
    }));
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        rules_text: text.into(),
        abilities: Abilities {
            activated: on_battlefield(abilities),
            static_abilities: on_battlefield(vec![choose_creature_type()]),
            ..Default::default()
        },
        ..Default::default()
    }
}
