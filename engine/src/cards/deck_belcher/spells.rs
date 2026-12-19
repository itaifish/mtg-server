use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, filter, instant, not, restricted, sorcery, subtypes, FIRST_TARGET, M1,
    M3, M4, U, X,
};
use super::lands::{land_face, with_land_face, LandEntry};
use super::texts::{
    DISRUPTING_SHOAL_ID, DISRUPTING_SHOAL_TEXT, FLARE_OF_DENIAL_ID, FLARE_OF_DENIAL_TEXT,
    FLUSTERSTORM_ID, FLUSTERSTORM_TEXT, INUNDATED_ARCHIVE_TEXT, JWARI_DISRUPTION_ID,
    JWARI_DISRUPTION_TEXT, JWARI_RUINS_TEXT, ORDERLY_PLAZA_TEXT, SEA_GATE_REBORN_TEXT,
    SEA_GATE_RESTORATION_ID, SEA_GATE_RESTORATION_TEXT, SUPPRESSION_RAY_ID, SUPPRESSION_RAY_TEXT,
    WATERLOGGED_TEACHINGS_ID, WATERLOGGED_TEACHINGS_TEXT, WHIR_OF_INVENTION_ID,
    WHIR_OF_INVENTION_TEXT,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::effect::belcher::BelcherEffect;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedValue, ObjectRef};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::{
    ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, TargetKind, Value,
};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol, ManaType};
use crate::game::zone::ZoneType;

const ARCANE: &str = "Arcane";
const SHOAL_EXILED_CARDS: usize = 1;
const FLARE_SACRIFICED: u32 = 1;
const ONE_CARD: u32 = 1;
const KEYWORD_INSTANCE: u32 = 1;
const TAX: ManaSymbol = ManaSymbol::Generic(1);
const BLUE_OR_BLACK: ManaSymbol = ManaSymbol::Hybrid(Color::Blue, Color::Black);
const WHITE_OR_BLUE: ManaSymbol = ManaSymbol::Hybrid(Color::White, Color::Blue);

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        disrupting_shoal(),
        jwari_disruption(),
        flare_of_denial(),
        whir_of_invention(),
        waterlogged_teachings(),
        suppression_ray(),
        sea_gate_restoration(),
        flusterstorm(),
    ]
}

fn target_spell() -> ObjectRef {
    ObjectRef::Spec(chosen(FIRST_TARGET, vec![TargetKind::Spell]))
}

/// CR 107.3, 118.9: cast for its alternative cost, X is the mana value of
/// the exiled card.
fn disrupting_shoal() -> CardDefinition {
    CardDefinition {
        subtypes: subtypes(&[ARCANE]),
        rules_text: DISRUPTING_SHOAL_TEXT.into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::pitch_any_turn(
                vec![Color::Blue],
                SHOAL_EXILED_CARDS,
            )],
            ..Default::default()
        },
        ..instant(
            "Disrupting Shoal",
            DISRUPTING_SHOAL_ID,
            cost(&[X, U, U]),
            &[Color::Blue],
            BelcherEffect::CounterIfManaValueIsX {
                spell: chosen(FIRST_TARGET, vec![TargetKind::Spell]),
            }
            .into(),
        )
    }
}

fn jwari_disruption() -> CardDefinition {
    let front = CardDefinition {
        rules_text: JWARI_DISRUPTION_TEXT.into(),
        ..instant(
            "Jwari Disruption",
            JWARI_DISRUPTION_ID,
            cost(&[M1, U]),
            &[Color::Blue],
            ExtendedEffect::CounterUnlessPays {
                entry: target_spell(),
                cost: cost(&[TAX]),
            }
            .into(),
        )
    };
    let back = land_face(
        "Jwari Ruins",
        JWARI_DISRUPTION_ID,
        JWARI_RUINS_TEXT,
        LandEntry::Tapped,
        &[ManaType::Blue],
    );
    with_land_face(front, back)
}

/// CR 118.9: the alternative cost is a sacrificed nontoken blue creature.
fn flare_of_denial() -> CardDefinition {
    let nontoken_blue_creature = vec![
        not(filter(ExtendedFilter::Token)),
        Filter::HasColor(Color::Blue),
        card_type(CardType::Creature),
    ];
    CardDefinition {
        rules_text: FLARE_OF_DENIAL_TEXT.into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::sacrifice(
                FLARE_SACRIFICED,
                nontoken_blue_creature,
            )],
            ..Default::default()
        },
        ..instant(
            "Flare of Denial",
            FLARE_OF_DENIAL_ID,
            cost(&[M1, U, U]),
            &[Color::Blue],
            ExtendedEffect::CounterSpell {
                spell: target_spell(),
            }
            .into(),
        )
    }
}

/// CR 702.126a
fn whir_of_invention() -> CardDefinition {
    CardDefinition {
        rules_text: WHIR_OF_INVENTION_TEXT.into(),
        casting: CastingRules {
            improvise: true,
            ..Default::default()
        },
        ..instant(
            "Whir of Invention",
            WHIR_OF_INVENTION_ID,
            cost(&[X, U, U, U]),
            &[Color::Blue],
            RampEffect::SearchWithManaValueAtMostX {
                filter: LibraryFilter {
                    card_types: vec![CardType::Artifact],
                    ..Default::default()
                },
            }
            .into(),
        )
    }
}

fn waterlogged_teachings() -> CardDefinition {
    let front = CardDefinition {
        rules_text: WATERLOGGED_TEACHINGS_TEXT.into(),
        ..instant(
            "Waterlogged Teachings",
            WATERLOGGED_TEACHINGS_ID,
            cost(&[M3, BLUE_OR_BLACK]),
            &[Color::Blue, Color::Black],
            Effect::SearchLibrary {
                filter: LibraryFilter {
                    card_types: vec![CardType::Instant],
                    or_keywords: vec![Keyword::Flash],
                    ..Default::default()
                },
                destination: ZoneType::Hand,
                count: ONE_CARD,
                reveal: true,
                tapped: false,
                shuffle: true,
            },
        )
    };
    let back = land_face(
        "Inundated Archive",
        WATERLOGGED_TEACHINGS_ID,
        INUNDATED_ARCHIVE_TEXT,
        LandEntry::Tapped,
        &[ManaType::Blue, ManaType::Black],
    );
    with_land_face(front, back)
}

fn suppression_ray() -> CardDefinition {
    let front = CardDefinition {
        rules_text: SUPPRESSION_RAY_TEXT.into(),
        ..sorcery(
            "Suppression Ray",
            SUPPRESSION_RAY_ID,
            cost(&[M3, WHITE_OR_BLUE, WHITE_OR_BLUE]),
            &[Color::White, Color::Blue],
            BelcherEffect::TapAllCreaturesThenStun {
                player: chosen(FIRST_TARGET, vec![TargetKind::Player]),
            }
            .into(),
        )
    };
    let back = land_face(
        "Orderly Plaza",
        SUPPRESSION_RAY_ID,
        ORDERLY_PLAZA_TEXT,
        LandEntry::Tapped,
        &[ManaType::White, ManaType::Blue],
    );
    with_land_face(front, back)
}

fn sea_gate_restoration() -> CardDefinition {
    let front = CardDefinition {
        rules_text: SEA_GATE_RESTORATION_TEXT.into(),
        ..sorcery(
            "Sea Gate Restoration",
            SEA_GATE_RESTORATION_ID,
            cost(&[M4, U, U, U]),
            &[Color::Blue],
            Effect::Sequence(vec![
                Effect::DrawCards {
                    count: Value::Extended(ExtendedValue::CardsInHand),
                    player: PlayerSpec::Controller,
                },
                Effect::DrawCards {
                    count: Value::Constant(ONE_CARD),
                    player: PlayerSpec::Controller,
                },
                ExtendedEffect::NoMaximumHandSize {
                    player: PlayerSpec::Controller,
                }
                .into(),
            ]),
        )
    };
    let back = land_face(
        "Sea Gate, Reborn",
        SEA_GATE_RESTORATION_ID,
        SEA_GATE_REBORN_TEXT,
        LandEntry::PayLifeOrTapped,
        &[ManaType::Blue],
    );
    with_land_face(front, back)
}

/// CR 702.40a
fn flusterstorm() -> CardDefinition {
    let instant_or_sorcery = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![filter(ExtendedFilter::AnyOf(vec![
            card_type(CardType::Instant),
            card_type(CardType::Sorcery),
        ]))],
    );
    CardDefinition {
        rules_text: FLUSTERSTORM_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Storm, KEYWORD_INSTANCE)]),
        ..instant(
            "Flusterstorm",
            FLUSTERSTORM_ID,
            cost(&[U]),
            &[Color::Blue],
            ExtendedEffect::CounterUnlessPays {
                entry: ObjectRef::Spec(chosen(FIRST_TARGET, vec![instant_or_sorcery])),
                cost: cost(&[TAX]),
            }
            .into(),
        )
    }
}
