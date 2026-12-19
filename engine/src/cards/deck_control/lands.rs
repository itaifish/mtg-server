use std::collections::HashMap;

use super::super::builders::{
    card_type, chosen, cost, filter, on_battlefield, subtypes, FIRST_TARGET, M2, M3, U, W,
};
use super::super::deck_affinity::pay_life_or_tapped;
use super::super::lands::surveil_land;
use super::as_enters;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, ISLAND, MOUNTAIN, PLAINS, SWAMP,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::CastingRules;
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec,
    Value,
};
use crate::game::event::EventModification;
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaType};
use crate::game::zone::ZoneType;

const SHOCK_LIFE: u32 = 2;
const HENGE_LOOK: u32 = 5;
const SAGA: &str = "Saga";
const ELEMENTAL: &str = "Elemental";
const COLONNADE_POWER: i32 = 4;
const COLONNADE_TOUGHNESS: i32 = 4;
const ONE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        shock_land(
            "Hallowed Fountain",
            "f1750962-a87c-49f6-b731-02ae971ac6ea",
            [PLAINS, ISLAND],
            "({T}: Add {W} or {U}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
        ),
        shock_land(
            "Godless Shrine",
            "73864fcc-1bde-4bc0-831e-2b93e546e417",
            [PLAINS, SWAMP],
            "({T}: Add {W} or {B}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
        ),
        surveil_land(
            "Meticulous Archive",
            "ccfb8b4d-651c-418a-aa19-cb23105b3f2f",
            [PLAINS, ISLAND],
            "({T}: Add {W} or {U}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
        ),
        surveil_land(
            "Thundering Falls",
            "d2bcff58-7a8a-46ef-b6b3-39501d4c8e6e",
            [ISLAND, MOUNTAIN],
            "({T}: Add {U} or {R}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
        ),
        monumental_henge(),
        geier_reach_sanitarium(),
        otawara(),
        celestial_colonnade(),
    ]
}

/// CR 614.12a: a land with two basic land types that enters tapped unless
/// its controller pays 2 life. The subtypes supply the mana abilities
/// (CR 305.6).
fn shock_land(
    name: &str,
    oracle_id: &str,
    land_types: [&str; 2],
    rules_text: &str,
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&land_types),
        rules_text: rules_text.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![pay_life_or_tapped(SHOCK_LIFE)]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn land(name: &str, oracle_id: &str, rules_text: &str, abilities: Abilities) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        rules_text: rules_text.into(),
        abilities,
        ..Default::default()
    }
}

/// CR 700.6: artifacts, legendaries and Sagas are historic.
fn historic() -> Filter {
    filter(ExtendedFilter::AnyOf(vec![
        card_type(CardType::Artifact),
        filter(ExtendedFilter::Supertype(Supertype::Legendary)),
        Filter::HasSubtype(SAGA.into()),
    ]))
}

fn monumental_henge() -> CardDefinition {
    let controls_plains = Condition::ControlPermanent(Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![Filter::HasSubtype(PLAINS.into())],
    });
    let look = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2, W, W])), AbilityCost::TapSelf],
        ControlEffect::LookAtTopMayTake {
            count: HENGE_LOOK,
            filters: vec![historic()],
        }
        .into(),
    );
    land(
        "Monumental Henge",
        "c48df45c-3513-4d56-aed6-30c2f3a759cd",
        "This land enters tapped unless you control a Plains.\n{T}: Add {W}.\n{2}{W}{W}, {T}: Look at the top five cards of your library. You may reveal a historic card from among them and put it into your hand. Put the rest on the bottom of your library in a random order. (Artifacts, legendaries, and Sagas are historic.)",
        Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::White), look]),
            static_abilities: on_battlefield(vec![as_enters(
                EventModification::EntersTappedUnless(controls_plains),
            )]),
            ..Default::default()
        },
    )
}

fn geier_reach_sanitarium() -> CardDefinition {
    let loot = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2])), AbilityCost::TapSelf],
        Effect::Sequence(vec![
            Effect::DrawCards {
                count: Value::Constant(ONE),
                player: PlayerSpec::Each,
            },
            Effect::Discard {
                count: Value::Constant(ONE),
                player: PlayerSpec::Each,
            },
        ]),
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        ..land(
            "Geier Reach Sanitarium",
            "7b9fafe7-d26a-4ed5-b4c4-ce13763770b5",
            "{T}: Add {C}.\n{2}, {T}: Each player draws a card, then discards a card.",
            Abilities {
                activated: on_battlefield(vec![
                    ActivatedAbility::tap_for(ManaType::Colorless),
                    loot,
                ]),
                ..Default::default()
            },
        )
    }
}

/// CR 207.2c, 113.6: channel marks an activated ability that functions
/// only while the card is in its owner's hand.
fn otawara() -> CardDefinition {
    let channel = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M3, U])), AbilityCost::DiscardSelf],
        Effect::Bounce {
            target: chosen(
                FIRST_TARGET,
                vec![
                    TargetKind::Artifact,
                    TargetKind::Creature,
                    TargetKind::Enchantment,
                    TargetKind::Planeswalker,
                ],
            ),
        },
    );
    let legendary_creatures = Value::Count(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![filter(ExtendedFilter::Supertype(Supertype::Legendary))],
    });
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        casting: CastingRules {
            hand_ability_reduction: Some(legendary_creatures),
            ..Default::default()
        },
        ..land(
            "Otawara, Soaring City",
            "e9b6a394-691c-425a-9307-76d8edc7375e",
            "{T}: Add {U}.\nChannel — {3}{U}, Discard this card: Return target artifact, creature, enchantment, or planeswalker to its owner's hand. This ability costs {1} less to activate for each legendary creature you control.",
            Abilities {
                activated: HashMap::from([
                    (
                        ZoneType::Battlefield,
                        vec![ActivatedAbility::tap_for(ManaType::Blue)],
                    ),
                    (ZoneType::Hand, vec![channel]),
                ]),
                ..Default::default()
            },
        )
    }
}

/// CR 613.1d to 613.4b: the land becomes a creature in the layers of its
/// types, colors, abilities, and power and toughness.
fn celestial_colonnade() -> CardDefinition {
    let until_end_of_turn = |layer, modification| -> Effect {
        ExtendedEffect::Continuous {
            target: TargetSpec::Source,
            layer,
            modification,
            duration: Duration::UntilEndOfTurn,
        }
        .into()
    };
    let animate = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M3, W, U]))],
        Effect::Sequence(vec![
            until_end_of_turn(
                Layer::Type,
                Modification::AddTypes {
                    card_types: vec![CardType::Creature],
                    subtypes: vec![ELEMENTAL.into()],
                    supertypes: vec![],
                },
            ),
            until_end_of_turn(
                Layer::Color,
                Modification::SetColors(vec![Color::White, Color::Blue]),
            ),
            until_end_of_turn(Layer::Ability, Modification::AddKeyword(Keyword::Flying)),
            until_end_of_turn(Layer::Ability, Modification::AddKeyword(Keyword::Vigilance)),
            until_end_of_turn(
                Layer::PowerToughnessB,
                Modification::SetPT {
                    power: COLONNADE_POWER,
                    toughness: COLONNADE_TOUGHNESS,
                },
            ),
        ]),
    );
    land(
        "Celestial Colonnade",
        "876ac6f6-74de-4666-84c6-83d81f054723",
        "This land enters tapped.\n{T}: Add {W} or {U}.\n{3}{W}{U}: Until end of turn, this land becomes a 4/4 white and blue Elemental creature with flying and vigilance. It's still a land.",
        Abilities {
            activated: on_battlefield(vec![
                ActivatedAbility::tap_for(ManaType::White),
                ActivatedAbility::tap_for(ManaType::Blue),
                animate,
            ]),
            static_abilities: on_battlefield(vec![as_enters(EventModification::EntersTapped)]),
            ..Default::default()
        },
    )
}
