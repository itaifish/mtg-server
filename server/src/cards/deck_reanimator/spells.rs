use super::super::builders::{
    card_type, chosen, cost, filter, instant, restricted, subtypes, B, FIRST_TARGET, M1, M2, U, W,
    X,
};
use super::texts::*;
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{
    AdditionalCost, AlternativeCost, AlternativeCostKind, CastZone, CastingRules, CostComponent,
    Splice,
};
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::reanimator::ReanimatorEffect;
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, TargetKind, Value};
use crate::game::mana::{Color, ManaCost};
use crate::game::zone::ZoneType;

const ARCANE: &str = "Arcane";
const MENDING_LIFE: u32 = 2;
const MENDING_CARDS: u32 = 2;
const GAZE_SURVEIL: u32 = 3;
const MARCH_REDUCTION_EACH: u32 = 2;
const MARCH_COST_LABEL: &str = "Exile white cards from your hand";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        faithful_mending(),
        otherworldly_gaze(),
        goryos_vengeance(),
        march_of_otherworldly_light(),
    ]
}

/// CR 702.34a: "Flashback [cost]" lets the card be cast from the graveyard
/// for that cost, and it is exiled as it leaves the stack.
pub(in crate::cards) fn flashback(mana: ManaCost) -> CastingRules {
    CastingRules {
        alternative_costs: vec![AlternativeCost {
            kind: AlternativeCostKind::Flashback,
            mana,
            cast_from: CastZone::Only(ZoneType::Graveyard),
            components: vec![],
            any_turn: false,
            your_turn_only: false,
        }],
        ..Default::default()
    }
}

fn faithful_mending() -> CardDefinition {
    let effect = Effect::Sequence(vec![
        Effect::GainLife {
            amount: Value::Constant(MENDING_LIFE),
            player: PlayerSpec::Controller,
        },
        Effect::DrawCards {
            count: Value::Constant(MENDING_CARDS),
            player: PlayerSpec::Controller,
        },
        Effect::Discard {
            count: Value::Constant(MENDING_CARDS),
            player: PlayerSpec::Controller,
        },
    ]);
    CardDefinition {
        rules_text: FAITHFUL_MENDING_TEXT.into(),
        casting: flashback(cost(&[M1, W, U])),
        ..instant(
            "Faithful Mending",
            FAITHFUL_MENDING_ID,
            cost(&[W, U]),
            &[Color::White, Color::Blue],
            effect,
        )
    }
}

fn otherworldly_gaze() -> CardDefinition {
    CardDefinition {
        rules_text: OTHERWORLDLY_GAZE_TEXT.into(),
        casting: flashback(cost(&[M1, U])),
        ..instant(
            "Otherworldly Gaze",
            OTHERWORLDLY_GAZE_ID,
            cost(&[U]),
            &[Color::Blue],
            Effect::Surveil {
                count: Value::Constant(GAZE_SURVEIL),
                player: PlayerSpec::Controller,
            },
        )
    }
}

/// CR 702.47a: "Splice onto Arcane {2}{B}".
fn goryos_vengeance() -> CardDefinition {
    let legendary_creature_card = restricted(
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
        ControllerFilter::You,
        vec![
            card_type(CardType::Creature),
            filter(ExtendedFilter::Supertype(Supertype::Legendary)),
        ],
    );
    let effect = ReanimatorEffect::ReturnWithHasteUntilEndStep {
        target: chosen(FIRST_TARGET, vec![legendary_creature_card]),
    };
    let mut card = CardDefinition {
        rules_text: GORYOS_VENGEANCE_TEXT.into(),
        ..instant(
            "Goryo's Vengeance",
            GORYOS_VENGEANCE_ID,
            cost(&[M1, B]),
            &[Color::Black],
            effect.into(),
        )
    };
    card.subtypes = subtypes(&[ARCANE]);
    card.casting.splice = Some(Splice {
        onto_subtype: ARCANE.into(),
        cost: cost(&[M2, B]),
    });
    card
}

/// The exiled permanent's mana value is checked as the spell is cast
/// (the target) and again as it resolves. CR 601.2f: each white card
/// exiled from the hand takes {2} off the total cost, X included, but not
/// the {W}.
fn march_of_otherworldly_light() -> CardDefinition {
    let small = |kind| {
        restricted(
            kind,
            ControllerFilter::Any,
            vec![filter(ExtendedFilter::ManaValueAtMostX)],
        )
    };
    let target = chosen(
        FIRST_TARGET,
        vec![
            small(TargetKind::Artifact),
            small(TargetKind::Creature),
            small(TargetKind::Enchantment),
        ],
    );
    let pitch = AdditionalCost {
        label: MARCH_COST_LABEL.into(),
        optional: false,
        mana: None,
        components: vec![CostComponent::ExileAnyNumberFromHand {
            colors: vec![Color::White],
            generic_each: MARCH_REDUCTION_EACH,
        }],
    };
    CardDefinition {
        rules_text: MARCH_TEXT.into(),
        casting: CastingRules {
            additional_costs: vec![pitch],
            ..Default::default()
        },
        ..instant(
            "March of Otherworldly Light",
            MARCH_ID,
            cost(&[X, W]),
            &[Color::White],
            ExtendedEffect::ExileIfManaValueAtMost {
                target,
                limit: Value::X,
            }
            .into(),
        )
    }
}
