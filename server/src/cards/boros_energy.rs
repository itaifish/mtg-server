use super::builders::{on_battlefield, subtypes};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, MOUNTAIN, PLAINS,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::{Condition, ControllerFilter, Filter, Selector};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::ManaType;
use crate::game::zone::ZoneType;

const SHOCK_LAND_LIFE: u32 = 2;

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
        abilities: Abilities {
            static_abilities,
            ..Default::default()
        },
        ..Default::default()
    }
}

// TODO: "{R}, {T}, Exert this land: Add {R}{R}. If that mana is spent on a
// creature spell, it gains haste until end of turn."
fn arena_of_glory() -> CardDefinition {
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
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Red)]),
            static_abilities,
            ..Default::default()
        },
        ..Default::default()
    }
}
