use super::builders::{cost, on_battlefield, subtypes, R};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, MOUNTAIN, PLAINS,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::{Condition, ControllerFilter, Filter, Selector};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::{ManaProduction, ManaRestriction, ManaType};
use crate::game::zone::ZoneType;

const SHOCK_LAND_LIFE: u32 = 2;
const SACRED_FOUNDRY_TEXT: &str = "({T}: Add {R} or {W}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.";
const EXERT_MANA: u32 = 2;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![sacred_foundry(), arena_of_glory()]
}

/// The Mountain and Plains subtypes supply "{T}: Add {R} or {W}" (CR 305.6).
fn sacred_foundry() -> CardDefinition {
    let static_abilities = on_battlefield(vec![StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::ChooseOrElse {
            cost: vec![AbilityCost::PayLife(SHOCK_LAND_LIFE)],
            fallback: Box::new(EventModification::EntersTapped),
        },
        is_self_replacement: true,
    }]);
    CardDefinition {
        name: "Sacred Foundry".into(),
        oracle_id: "45181cb8-2090-4471-ba90-e5a8f04d525f".into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&[MOUNTAIN, PLAINS]),
        rules_text: SACRED_FOUNDRY_TEXT.into(),
        abilities: Abilities {
            static_abilities,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// CR 106.6: the mana of the second ability gives haste to a creature
/// spell it is spent on.
fn arena_of_glory() -> CardDefinition {
    let exert_for_mana = ActivatedAbility::mana(
        vec![
            AbilityCost::Mana(cost(&[R])),
            AbilityCost::TapSelf,
            AbilityCost::ExertSelf,
        ],
        vec![ManaProduction {
            mana_type: ManaType::Red,
            amount: EXERT_MANA,
            restriction: Some(ManaRestriction::HasteForCreatureSpell),
        }],
    );
    let static_abilities = on_battlefield(vec![StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersTappedUnless(Condition::ControlPermanent(
            Selector::Permanents {
                controller: ControllerFilter::You,
                filters: vec![Filter::HasSubtype(MOUNTAIN.into())],
            },
        )),
        is_self_replacement: true,
    }]);
    CardDefinition {
        name: "Arena of Glory".into(),
        oracle_id: "63dfe794-5f56-41ec-9883-5523b41cc3e0".into(),
        card_types: vec![CardType::Land],
        rules_text: "This land enters tapped unless you control a Mountain.\n{T}: Add {R}.\n{R}, {T}, Exert this land: Add {R}{R}. If any of that mana is spent on a creature spell, it gains haste until end of turn. (An exerted permanent won't untap during your next untap step.)".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![
                ActivatedAbility::tap_for(ManaType::Red),
                exert_for_mana,
            ]),
            static_abilities,
            ..Default::default()
        },
        ..Default::default()
    }
}
