use super::builders::{cost, has_type, on_battlefield, subtypes, W};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility, MOUNTAIN, PLAINS,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::{Color, ManaType};
use crate::game::zone::ZoneType;

const SHOCK_LAND_LIFE: u32 = 2;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![sacred_foundry(), arena_of_glory(), guide_of_souls()]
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

// TODO: "Whenever you attack, you may pay {E}{E}{E}. When you do, put two
// +1/+1 counters and a flying counter on target attacking creature. It becomes
// an Angel in addition to its other types."
fn guide_of_souls() -> CardDefinition {
    let triggered = on_battlefield(vec![TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![
            TriggerFilter::ObjectMatches(vec![has_type(CardType::Creature)]),
            TriggerFilter::Not(Box::new(TriggerFilter::IsSelf)),
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
        ],
        effect: Effect::Sequence(vec![
            Effect::GainLife {
                amount: Value::Constant(1),
                player: PlayerSpec::Controller,
            },
            Effect::GainEnergy {
                amount: Value::Constant(1),
                player: PlayerSpec::Controller,
            },
        ]),
        needs_targets: false,
        description: "Whenever another creature you control enters, you gain 1 life and get {E}."
            .into(),
    }]);
    CardDefinition {
        name: "Guide of Souls".into(),
        oracle_id: "b304ac72-7f40-40de-b8d6-6392909b6029".into(),
        mana_cost: Some(cost(&[W])),
        colors: vec![Color::White],
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Spirit"]),
        power: Some(1),
        toughness: Some(1),
        abilities: Abilities {
            triggered,
            ..Default::default()
        },
        ..Default::default()
    }
}
