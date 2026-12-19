use super::super::builders::{cost, on_battlefield, sorcery, M2, R};
use crate::game::ability::{Abilities, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::combo::ComboEffect;
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::{Color, ManaType};
use crate::game::zone::ZoneType;

const AWAKENING_ORACLE_ID: &str = "ff0ab867-b710-4b1a-baed-95fc3cf68f79";
const DRAW_EXTRA: u32 = 1;
const STONEFORGE_TEXT: &str = "This land enters tapped.\n{T}: Add {R}.";
const AWAKENING_TEXT: &str = "Put any number of cards from your hand on the bottom of your library, then draw that many cards plus one.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![valakut_awakening()]
}

/// CR 712.1: the back face is a land, played in place of the front face.
fn valakut_stoneforge() -> CardDefinition {
    let enters_tapped = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersTapped,
        is_self_replacement: true,
    };
    CardDefinition {
        name: "Valakut Stoneforge".into(),
        oracle_id: AWAKENING_ORACLE_ID.into(),
        card_types: vec![CardType::Land],
        rules_text: STONEFORGE_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Red)]),
            static_abilities: on_battlefield(vec![enters_tapped]),
            ..Default::default()
        },
        modal: true,
        ..Default::default()
    }
}

fn valakut_awakening() -> CardDefinition {
    CardDefinition {
        rules_text: AWAKENING_TEXT.into(),
        modal: true,
        back_face: Some(Box::new(valakut_stoneforge())),
        ..sorcery(
            "Valakut Awakening",
            AWAKENING_ORACLE_ID,
            cost(&[M2, R]),
            &[Color::Red],
            ComboEffect::BottomAnyNumberThenDraw { extra: DRAW_EXTRA }.into(),
        )
    }
}
