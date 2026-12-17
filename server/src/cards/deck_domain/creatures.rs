use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, on_battlefield, statics, triggered, vanilla, FIRST_TARGET, G, R,
};
use super::texts::{KAVU_ID, KAVU_TEXT, SCION_ID, SCION_TEXT};
use crate::game::ability::{Abilities, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::CastingRules;
use crate::game::continuous::{AffectedSelector, Layer, Modification, StaticContinuous};
use crate::game::effect::extended::{
    EffectMode, ExtendedCondition, ExtendedEffect, ExtendedTargetKind, ExtendedValue,
};
use crate::game::effect::{Condition, ControllerFilter, Effect, Filter, TargetKind, Value};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol};

const ONE: u32 = 1;
const NOTHING: u32 = 0;
const SCION_COST: ManaSymbol = ManaSymbol::Generic(12);
const SCION_REDUCTION_PER_TYPE: u32 = 2;
const SCION_SIZE: i32 = 4;
/// The printed `*` of a power or toughness that an ability of the card sets.
const STAR: i32 = 0;
const KAVU_ATTACK: &str = "Whenever this creature attacks, choose one.";
const KAVU_LOOT: &str = "Discard a card. If you do, draw a card.";
const KAVU_EXILE: &str = "Exile up to one target card from a graveyard.";
/// The keyword Scion of Draco gives a creature of each color.
const SCION_KEYWORDS: [(Color, Keyword); 5] = [
    (Color::White, Keyword::Vigilance),
    (Color::Blue, Keyword::Hexproof),
    (Color::Black, Keyword::Lifelink),
    (Color::Red, Keyword::FirstStrike),
    (Color::Green, Keyword::Trample),
];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![territorial_kavu(), scion_of_draco()]
}

/// CR 604.3: the first ability is a characteristic-defining ability.
fn territorial_kavu() -> CardDefinition {
    let size = StaticContinuous {
        layer: Layer::PowerToughnessA,
        affected: AffectedSelector::Source,
        modification: Modification::SetPTToDomain,
        condition: None,
    };
    // "If you do": a player with no card in hand discards nothing and does
    // not draw.
    let loot = Effect::Conditional {
        condition: Condition::Extended(ExtendedCondition::Not(Box::new(Condition::Extended(
            ExtendedCondition::HandEmpty,
        )))),
        then_effect: Box::new(
            ExtendedEffect::DiscardThenDraw {
                discard: ONE,
                draw: ONE,
                token: None,
            }
            .into(),
        ),
        else_effect: None,
    };
    let exile = ExtendedEffect::ExileGraveyardCard {
        target: chosen(
            FIRST_TARGET,
            vec![TargetKind::Extended(ExtendedTargetKind::CardInGraveyard)],
        ),
        life_if_creature: NOTHING,
        draw_if_noncreature: NOTHING,
    };
    let attack = TriggeredAbility {
        target_optional: true,
        ..triggered(
            TriggerEvent::Attacks,
            vec![TriggerFilter::SourceAttacks],
            ExtendedEffect::ChooseModes {
                min: ONE,
                max: ONE,
                modes: vec![
                    EffectMode {
                        label: KAVU_LOOT.into(),
                        effect: loot,
                    },
                    EffectMode {
                        label: KAVU_EXILE.into(),
                        effect: exile.into(),
                    },
                ],
                raised_max: None,
            }
            .into(),
            KAVU_ATTACK,
        )
    };
    CardDefinition {
        rules_text: KAVU_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![attack]),
            static_abilities: on_battlefield(vec![size.into()]),
            ..Default::default()
        },
        ..vanilla(
            "Territorial Kavu",
            KAVU_ID,
            cost(&[R, G]),
            &[Color::Red, Color::Green],
            STAR,
            STAR,
            &["Kavu"],
        )
    }
}

/// CR 613.1f: each keyword is given in layer 6, after layer 5 set the
/// colors of the creature.
fn scion_of_draco() -> CardDefinition {
    let grants = SCION_KEYWORDS
        .iter()
        .map(|(color, keyword)| {
            StaticContinuous {
                layer: Layer::Ability,
                affected: AffectedSelector::Matching {
                    controller: ControllerFilter::You,
                    filters: vec![card_type(CardType::Creature), Filter::HasColor(*color)],
                },
                modification: Modification::AddKeyword(keyword.clone()),
                condition: None,
            }
            .into()
        })
        .collect();
    CardDefinition {
        card_types: vec![CardType::Artifact, CardType::Creature],
        rules_text: SCION_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        abilities: statics(grants),
        casting: CastingRules {
            generic_reduction: Some(Value::Extended(ExtendedValue::Times {
                factor: SCION_REDUCTION_PER_TYPE,
                value: Box::new(Value::Extended(ExtendedValue::Domain)),
            })),
            ..Default::default()
        },
        ..vanilla(
            "Scion of Draco",
            SCION_ID,
            cost(&[SCION_COST]),
            &[],
            SCION_SIZE,
            SCION_SIZE,
            &["Dragon"],
        )
    }
}
