use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, enters, enters_with, filter, not, on_battlefield, statics, triggered,
    vanilla, B, FIRST_TARGET, M1, M2, R,
};
use super::delirium;
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{AffectedSelector, Layer, Modification, StaticContinuous};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter};
use crate::game::effect::supplemental::SupplementalEffect;
use crate::game::effect::{Effect, Filter, PlayerSpec, TargetKind, TargetSpec, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

/// Nethergoyf's toughness is its power plus 1.
const GOYF_TOUGHNESS_BONUS: i32 = 1;
const GOYF_ESCAPE_CARD_TYPES: u32 = 4;
const MANIPULATOR_MILL: u32 = 3;
const MANIPULATOR_POWER_BONUS: i32 = 2;
const MANIPULATOR_CARDS_PER_BONUS: u32 = 7;
const MOONSHADOW_COUNTERS: u32 = 6;
const ONE: u32 = 1;
/// CR 110.4: the card types of permanent cards.
const PERMANENT_TYPES: [CardType; 6] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Land,
    CardType::Planeswalker,
];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        nethergoyf(),
        dark_matter_manipulator(),
        moonshadow(),
        fear_of_missing_out(),
    ]
}

fn on_source(layer: Layer, modification: Modification) -> StaticAbility {
    StaticContinuous {
        layer,
        affected: AffectedSelector::Source,
        modification,
        condition: None,
    }
    .into()
}

/// CR 604.3: the power and toughness are defined on the battlefield. In
/// every other zone the card shows 0/1.
fn nethergoyf() -> CardDefinition {
    CardDefinition {
        rules_text: "Nethergoyf's power is equal to the number of card types among cards in your graveyard and its toughness is equal to that number plus 1.\nEscape—{2}{B}, Exile any number of other cards from your graveyard with four or more card types among them. (You may cast this card from your graveyard for its escape cost.)".into(),
        abilities: statics(vec![on_source(
            Layer::PowerToughnessA,
            Modification::SetPTToCardTypesInGraveyard {
                toughness_bonus: GOYF_TOUGHNESS_BONUS,
            },
        )]),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::escape_with_card_types(
                cost(&[M2, B]),
                GOYF_ESCAPE_CARD_TYPES,
            )],
            ..Default::default()
        },
        ..vanilla(
            "Nethergoyf",
            "040cbd8a-a9e5-454b-a5ae-9b66bb66b8e9",
            cost(&[B]),
            &[Color::Black],
            0,
            GOYF_TOUGHNESS_BONUS,
            &["Lhurgoyf"],
        )
    }
}

fn dark_matter_manipulator() -> CardDefinition {
    let mill = enters(
        Effect::Mill {
            count: Value::Constant(MANIPULATOR_MILL),
            player: PlayerSpec::Controller,
        },
        "When this creature enters, mill three cards.",
    );
    CardDefinition {
        rules_text: "When this creature enters, mill three cards.\nThis creature gets +2/+0 for every seven cards in your graveyard.".into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![mill]),
            static_abilities: on_battlefield(vec![on_source(
                Layer::PowerToughnessC,
                Modification::ModifyPTPerCardsInGraveyard {
                    power: MANIPULATOR_POWER_BONUS,
                    toughness: 0,
                    per: MANIPULATOR_CARDS_PER_BONUS,
                },
            )]),
            ..Default::default()
        },
        ..vanilla(
            "Dark Matter Manipulator",
            "6a3862f0-8dfc-4ac9-8eb9-faefcad685d4",
            cost(&[B]),
            &[Color::Black],
            1,
            2,
            &["Human", "Warlock"],
        )
    }
}

fn moonshadow() -> CardDefinition {
    let minus = CounterType::minus_one_minus_one;
    let permanent_card = Filter::Extended(ExtendedFilter::AnyOf(
        PERMANENT_TYPES.into_iter().map(card_type).collect(),
    ));
    // Tokens are not cards (CR 111.6).
    let grows = triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Graveyard,
        },
        vec![
            TriggerFilter::OwnedBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![
                permanent_card,
                not(filter(ExtendedFilter::Token)),
            ]),
            TriggerFilter::SourceHasCounter(minus()),
            TriggerFilter::OncePerBatch,
        ],
        Effect::RemoveCounters {
            target: TargetSpec::Source,
            counter: minus(),
            count: Value::Constant(ONE),
        },
        "Whenever one or more permanent cards are put into your graveyard from anywhere while this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.",
    );
    CardDefinition {
        rules_text: "Menace\nThis creature enters with six -1/-1 counters on it.\nWhenever one or more permanent cards are put into your graveyard from anywhere while this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.".into(),
        keywords: BTreeMap::from([(Keyword::Menace, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![grows]),
            static_abilities: on_battlefield(vec![enters_with(
                minus(),
                Value::Constant(MOONSHADOW_COUNTERS),
            )]),
            ..Default::default()
        },
        ..vanilla(
            "Moonshadow",
            "a3635b3f-839c-4fe5-83a5-7c70e8630184",
            cost(&[B]),
            &[Color::Black],
            7,
            7,
            &["Elemental"],
        )
    }
}

fn fear_of_missing_out() -> CardDefinition {
    let loot = enters(
        ExtendedEffect::DiscardThenDraw {
            discard: ONE,
            draw: ONE,
            token: None,
        }
        .into(),
        "When this creature enters, discard a card, then draw a card.",
    );
    // CR 603.4: the delirium check is an intervening "if".
    let extra_combat = triggered(
        TriggerEvent::Attacks,
        vec![
            TriggerFilter::SourceAttacks,
            TriggerFilter::SourceFirstAttackThisTurn,
            TriggerFilter::InterveningIf(delirium()),
        ],
        Effect::Sequence(vec![
            Effect::Untap {
                target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
            },
            SupplementalEffect::AdditionalCombatPhase.into(),
        ]),
        "Delirium — Whenever this creature attacks for the first time each turn, if there are four or more card types among cards in your graveyard, untap target creature. After this phase, there is an additional combat phase.",
    );
    CardDefinition {
        rules_text: "When this creature enters, discard a card, then draw a card.\nDelirium — Whenever this creature attacks for the first time each turn, if there are four or more card types among cards in your graveyard, untap target creature. After this phase, there is an additional combat phase.".into(),
        card_types: vec![CardType::Enchantment, CardType::Creature],
        abilities: Abilities {
            triggered: on_battlefield(vec![loot, extra_combat]),
            ..Default::default()
        },
        ..vanilla(
            "Fear of Missing Out",
            "236ce592-1321-4a7c-b695-fd84496f8924",
            cost(&[M1, R]),
            &[Color::Red],
            2,
            3,
            &["Nightmare"],
        )
    }
}
