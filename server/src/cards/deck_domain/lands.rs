use super::super::builders::{cost, on_battlefield, subtypes, M3};
use super::super::deck_rakdos::cycling;
use super::super::lands::surveil_land;
use super::texts::{INDATHA_TRIOME_ID, INDATHA_TRIOME_TEXT, LUSH_PORTICO_ID, LUSH_PORTICO_TEXT};
use crate::game::ability::{Abilities, AbilityCost, StaticAbility, FOREST, PLAINS, SWAMP};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::zone::ZoneType;

const ONE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        indatha_triome(),
        surveil_land(
            "Lush Portico",
            LUSH_PORTICO_ID,
            [FOREST, PLAINS],
            LUSH_PORTICO_TEXT,
        ),
    ]
}

/// CR 305.6: the three basic land types supply the mana abilities.
fn indatha_triome() -> CardDefinition {
    let enters_tapped = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersTapped,
        is_self_replacement: true,
    };
    let draw = Effect::DrawCards {
        count: Value::Constant(ONE),
        player: PlayerSpec::Controller,
    };
    CardDefinition {
        name: "Indatha Triome".into(),
        oracle_id: INDATHA_TRIOME_ID.into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&[PLAINS, SWAMP, FOREST]),
        rules_text: INDATHA_TRIOME_TEXT.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![enters_tapped]),
            ..cycling(AbilityCost::Mana(cost(&[M3])), draw)
        },
        ..Default::default()
    }
}
