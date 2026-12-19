use super::super::builders::{
    any_target, card_type, chosen, cost, instant, on_battlefield, restricted, sorcery, subtypes,
    FIRST_TARGET, G, M1, M3, R,
};
use super::texts::{
    FARSEEK_ID, FARSEEK_TEXT, MINE_COLLAPSE_ID, MINE_COLLAPSE_TEXT, WRENN_AND_SIX_ID,
    WRENN_AND_SIX_TEXT,
};
use crate::game::ability::{Abilities, ActivatedAbility, ISLAND, MOUNTAIN, PLAINS, SWAMP};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{RampRule, RuleAbility};
use crate::game::effect::extended::ExtendedTargetKind;
use crate::game::effect::supplemental::SupplementalEffect;
use crate::game::effect::{ControllerFilter, Effect, Filter, LibraryFilter, TargetKind, Value};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const COLLAPSE_DAMAGE: u32 = 5;
const COLLAPSE_SACRIFICED: u32 = 1;
const ONE: u32 = 1;
const WRENN_LOYALTY: u32 = 3;
const WRENN_PLUS: i32 = 1;
const WRENN_MINUS: i32 = -1;
const WRENN_ULTIMATE: i32 = -7;
const WRENN_DAMAGE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![mine_collapse(), farseek(), wrenn_and_six()]
}

/// CR 118.9: the alternative cost is a sacrificed Mountain, and only on the
/// caster's turn.
fn mine_collapse() -> CardDefinition {
    CardDefinition {
        rules_text: MINE_COLLAPSE_TEXT.into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::sacrifice_on_your_turn(
                COLLAPSE_SACRIFICED,
                vec![Filter::HasSubtype(MOUNTAIN.into())],
            )],
            ..Default::default()
        },
        ..instant(
            "Mine Collapse",
            MINE_COLLAPSE_ID,
            cost(&[M3, R]),
            &[Color::Red],
            Effect::DealDamage {
                amount: Value::Constant(COLLAPSE_DAMAGE),
                target: chosen(
                    FIRST_TARGET,
                    vec![TargetKind::Creature, TargetKind::Planeswalker],
                ),
            },
        )
    }
}

/// CR 701.23: the land types name cards, so a nonbasic land with one of
/// them is found too.
fn farseek() -> CardDefinition {
    CardDefinition {
        rules_text: FARSEEK_TEXT.into(),
        ..sorcery(
            "Farseek",
            FARSEEK_ID,
            cost(&[M1, G]),
            &[Color::Green],
            Effect::SearchLibrary {
                filter: LibraryFilter {
                    any_subtypes: subtypes(&[PLAINS, ISLAND, SWAMP, MOUNTAIN]),
                    ..Default::default()
                },
                destination: ZoneType::Battlefield,
                count: ONE,
                reveal: false,
                tapped: true,
                shuffle: true,
            },
        )
    }
}

/// CR 702.81a: the emblem gives the instant and sorcery cards in its
/// controller's graveyard retrace.
fn wrenn_and_six() -> CardDefinition {
    let land_card = restricted(
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
        ControllerFilter::You,
        vec![card_type(CardType::Land)],
    );
    let regrow = ActivatedAbility::loyalty(
        WRENN_PLUS,
        Effect::Bounce {
            target: chosen(FIRST_TARGET, vec![land_card]),
        },
    )
    .optional_target();
    let ping = ActivatedAbility::loyalty(
        WRENN_MINUS,
        Effect::DealDamage {
            amount: Value::Constant(WRENN_DAMAGE),
            target: chosen(FIRST_TARGET, any_target()),
        },
    );
    let emblem = ActivatedAbility::loyalty(
        WRENN_ULTIMATE,
        SupplementalEffect::CreateEmblem {
            abilities: vec![RuleAbility::Ramp(RampRule::Retrace).into()],
        }
        .into(),
    );
    CardDefinition {
        name: "Wrenn and Six".into(),
        oracle_id: WRENN_AND_SIX_ID.into(),
        mana_cost: Some(cost(&[R, G])),
        colors: vec![Color::Red, Color::Green],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Wrenn"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(WRENN_LOYALTY),
        rules_text: WRENN_AND_SIX_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![regrow, ping, emblem]),
            ..Default::default()
        },
        ..Default::default()
    }
}
