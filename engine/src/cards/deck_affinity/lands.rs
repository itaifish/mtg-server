use super::super::builders::{card_type, cost, on_battlefield, subtypes, M1};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, ISLAND, MOUNTAIN,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::{ExtendedCondition, ExtendedEffect};
use crate::game::effect::{Condition, ControllerFilter, Effect, PlayerSpec, Selector, Value};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::{ManaProduction, ManaType};
use crate::game::zone::ZoneType;

const SHOCK_LIFE: u32 = 2;
/// Spirebluff Canal: "two or fewer other lands".
const FAST_LAND_LIMIT: u32 = 2;
const ISLET_LIFE: u32 = 1;
const REEF_DAMAGE: u32 = 1;
/// The two colors of the blue and red lands.
const BLUE_AND_RED: [ManaType; 2] = [ManaType::Blue, ManaType::Red];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        steam_vents(),
        spirebluff_canal(),
        fiery_islet(),
        shivan_reef(),
    ]
}

fn land(name: &str, oracle_id: &str, rules_text: &str) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        rules_text: rules_text.into(),
        ..Default::default()
    }
}

/// CR 614.1c: a replacement effect on how this land enters.
pub(super) fn enters(modification: EventModification) -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification,
        is_self_replacement: true,
    }
}

/// CR 614.12a: "As this land enters, you may pay N life. If you don't, it
/// enters tapped."
pub(in crate::cards) fn pay_life_or_tapped(life: u32) -> StaticAbility {
    enters(EventModification::ChooseOrElse {
        cost: vec![AbilityCost::PayLife(life)],
        fallback: Box::new(EventModification::EntersTapped),
    })
}

/// One mana ability per color, each with `costs`.
fn blue_or_red(costs: &[AbilityCost]) -> Vec<ActivatedAbility> {
    BLUE_AND_RED
        .iter()
        .map(|mana_type| {
            ActivatedAbility::mana(costs.to_vec(), vec![ManaProduction::new(*mana_type, 1)])
        })
        .collect()
}

fn steam_vents() -> CardDefinition {
    CardDefinition {
        subtypes: subtypes(&[ISLAND, MOUNTAIN]),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![pay_life_or_tapped(SHOCK_LIFE)]),
            ..Default::default()
        },
        ..land(
            "Steam Vents",
            "17039058-822d-409f-938c-b727a366ba63",
            "({T}: Add {U} or {R}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
        )
    }
}

fn spirebluff_canal() -> CardDefinition {
    // The land is not on the battlefield yet as the condition is read, so
    // "other lands" are all the lands its controller controls.
    let few_lands = Condition::Extended(ExtendedCondition::ControlsAtMost {
        selector: Selector::Permanents {
            controller: ControllerFilter::You,
            filters: vec![card_type(CardType::Land)],
        },
        count: FAST_LAND_LIMIT,
    });
    CardDefinition {
        abilities: Abilities {
            activated: on_battlefield(blue_or_red(&[AbilityCost::TapSelf])),
            static_abilities: on_battlefield(vec![enters(EventModification::EntersTappedUnless(
                few_lands,
            ))]),
            ..Default::default()
        },
        ..land(
            "Spirebluff Canal",
            "eb0d8093-5f93-4b25-9384-08f9731bfb28",
            "This land enters tapped unless you control two or fewer other lands.\n{T}: Add {U} or {R}.",
        )
    }
}

fn fiery_islet() -> CardDefinition {
    let mut abilities = blue_or_red(&[AbilityCost::TapSelf, AbilityCost::PayLife(ISLET_LIFE)]);
    abilities.push(ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M1])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        Effect::DrawCards {
            count: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
    ));
    CardDefinition {
        abilities: Abilities {
            activated: on_battlefield(abilities),
            ..Default::default()
        },
        ..land(
            "Fiery Islet",
            "026f4a4b-eedd-44e1-9d37-ca4fb8d6db98",
            "{T}, Pay 1 life: Add {U} or {R}.\n{1}, {T}, Sacrifice this land: Draw a card.",
        )
    }
}

/// CR 605.1a: the colored mana abilities deal damage as they resolve.
fn shivan_reef() -> CardDefinition {
    let damage = ExtendedEffect::DamagePlayers {
        amount: Value::Constant(REEF_DAMAGE),
        player: PlayerSpec::Controller,
    };
    let mut abilities = vec![ActivatedAbility::tap_for(ManaType::Colorless)];
    abilities.extend(BLUE_AND_RED.iter().map(|mana_type| {
        ActivatedAbility::mana_with_effect(
            vec![AbilityCost::TapSelf],
            vec![ManaProduction::new(*mana_type, 1)],
            damage.clone().into(),
        )
    }));
    CardDefinition {
        abilities: Abilities {
            activated: on_battlefield(abilities),
            ..Default::default()
        },
        ..land(
            "Shivan Reef",
            "0fe16212-66c3-4e45-a641-7391e9b2e304",
            "{T}: Add {C}.\n{T}: Add {U} or {R}. This land deals 1 damage to you.",
        )
    }
}
