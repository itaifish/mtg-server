use std::collections::BTreeMap;

use super::super::builders::{
    any_target, card_type, chosen, cost, instant, not, restricted, sorcery, subtypes, FIRST_TARGET,
    M2, R, U,
};
use super::super::deck_rakdos::delirium;
use crate::game::ability::{Abilities, MOUNTAIN};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules, Mode, ModeEffect, Modes};
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::effect::extended::{ExtendedEffect, ObjectRef};
use crate::game::effect::tempo::TempoEffect;
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, TargetKind, TargetSpec, TokenDefinition, Value,
};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol};

const DART_DAMAGE: u32 = 1;
const DART_SACRIFICED: u32 = 1;
const GROWTH_BONUS: i32 = 2;
const URGE_POWER_BONUS: i32 = 1;
const HEAT_DAMAGE: u32 = 2;
const HEAT_DELIRIUM_DAMAGE: u32 = 6;
const ITERATION_CARDS: u32 = 3;
/// Spell Pierce: "unless its controller pays {2}".
const PIERCE_TAX: ManaSymbol = M2;
const PHYREXIAN_GREEN: ManaSymbol = ManaSymbol::Phyrexian(Color::Green);
const FISH: &str = "Fish";
const FLOOD_MAW_TEXT: &str = "Gift a tapped Fish (You may promise an opponent a gift as you cast this spell. If you do, they create a tapped 1/1 blue Fish creature token before its other effects.)\nReturn target creature an opponent controls to its owner's hand. If the gift was promised, instead return target nonland permanent an opponent controls to its owner's hand.";
const NO_GIFT: &str = "Return target creature an opponent controls to its owner's hand.";
const GIFT_PROMISED: &str = "Gift a tapped Fish: an opponent creates a tapped 1/1 blue Fish creature token. Return target nonland permanent an opponent controls to its owner's hand.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        lava_dart(),
        mutagenic_growth(),
        violent_urge(),
        unholy_heat(),
        expressive_iteration(),
        spell_pierce(),
        into_the_flood_maw(),
    ]
}

fn target_creature() -> TargetSpec {
    chosen(FIRST_TARGET, vec![TargetKind::Creature])
}

/// "Target creature [modification] until end of turn."
fn until_end_of_turn(layer: Layer, modification: Modification) -> Effect {
    ExtendedEffect::Continuous {
        target: target_creature(),
        layer,
        modification,
        duration: Duration::UntilEndOfTurn,
    }
    .into()
}

fn pump(power: i32, toughness: i32) -> Effect {
    until_end_of_turn(
        Layer::PowerToughnessC,
        Modification::ModifyPT { power, toughness },
    )
}

fn gains(keyword: Keyword) -> Effect {
    until_end_of_turn(Layer::Ability, Modification::AddKeyword(keyword))
}

fn lava_dart() -> CardDefinition {
    CardDefinition {
        rules_text: "Lava Dart deals 1 damage to any target.\nFlashback—Sacrifice a Mountain. (You may cast this card from your graveyard for its flashback cost. Then exile it.)".into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::flashback_by_sacrificing(
                DART_SACRIFICED,
                vec![Filter::HasSubtype(MOUNTAIN.into())],
            )],
            ..Default::default()
        },
        ..instant(
            "Lava Dart",
            "e48891e3-30a2-4fc8-a858-cec33c6e4ab5",
            cost(&[R]),
            &[Color::Red],
            Effect::DealDamage {
                amount: Value::Constant(DART_DAMAGE),
                target: chosen(FIRST_TARGET, any_target()),
            },
        )
    }
}

fn mutagenic_growth() -> CardDefinition {
    CardDefinition {
        rules_text: "({G/P} can be paid with either {G} or 2 life.)\nTarget creature gets +2/+2 until end of turn.".into(),
        ..instant(
            "Mutagenic Growth",
            "c17b9e5b-58b6-4ccf-8283-945ba77429e7",
            cost(&[PHYREXIAN_GREEN]),
            &[Color::Green],
            pump(GROWTH_BONUS, GROWTH_BONUS),
        )
    }
}

fn violent_urge() -> CardDefinition {
    CardDefinition {
        rules_text: "Target creature gets +1/+0 and gains first strike until end of turn.\nDelirium — If there are four or more card types among cards in your graveyard, that creature gains double strike until end of turn.".into(),
        ..instant(
            "Violent Urge",
            "0ef80a38-f464-4d1f-9e81-d4087d6ecc9b",
            cost(&[R]),
            &[Color::Red],
            Effect::Sequence(vec![
                pump(URGE_POWER_BONUS, 0),
                gains(Keyword::FirstStrike),
                Effect::Conditional {
                    condition: delirium(),
                    then_effect: Box::new(gains(Keyword::DoubleStrike)),
                    else_effect: None,
                },
            ]),
        )
    }
}

fn unholy_heat() -> CardDefinition {
    let damage = |amount| Effect::DealDamage {
        amount: Value::Constant(amount),
        target: chosen(
            FIRST_TARGET,
            vec![TargetKind::Creature, TargetKind::Planeswalker],
        ),
    };
    CardDefinition {
        rules_text: "Unholy Heat deals 2 damage to target creature or planeswalker.\nDelirium — Unholy Heat deals 6 damage instead if there are four or more card types among cards in your graveyard.".into(),
        ..instant(
            "Unholy Heat",
            "b23cba46-6ed2-442d-bc39-7c4933f6b083",
            cost(&[R]),
            &[Color::Red],
            Effect::Conditional {
                condition: delirium(),
                then_effect: Box::new(damage(HEAT_DELIRIUM_DAMAGE)),
                else_effect: Some(Box::new(damage(HEAT_DAMAGE))),
            },
        )
    }
}

fn expressive_iteration() -> CardDefinition {
    CardDefinition {
        rules_text: "Look at the top three cards of your library. Put one of them into your hand, put one of them on the bottom of your library, and exile one of them. You may play the exiled card this turn.".into(),
        ..sorcery(
            "Expressive Iteration",
            "c7aecca5-2f67-4245-ab2d-e723d8b23a67",
            cost(&[U, R]),
            &[Color::Blue, Color::Red],
            TempoEffect::LookHandBottomExile {
                count: ITERATION_CARDS,
            }
            .into(),
        )
    }
}

fn spell_pierce() -> CardDefinition {
    let noncreature_spell = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![not(card_type(CardType::Creature))],
    );
    CardDefinition {
        rules_text: "Counter target noncreature spell unless its controller pays {2}.".into(),
        ..instant(
            "Spell Pierce",
            "d64b0848-0193-4025-ba62-63ecd8fb9f50",
            cost(&[U]),
            &[Color::Blue],
            ExtendedEffect::CounterUnlessPays {
                entry: ObjectRef::Spec(chosen(FIRST_TARGET, vec![noncreature_spell])),
                cost: cost(&[PIERCE_TAX]),
            }
            .into(),
        )
    }
}

/// A 1/1 blue Fish creature token.
fn fish() -> TokenDefinition {
    TokenDefinition {
        name: FISH.into(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&[FISH]),
        colors: vec![Color::Blue],
        power: Some(1),
        toughness: Some(1),
        keywords: BTreeMap::new(),
        abilities: Abilities::default(),
    }
}

/// CR 702.174a: the caster chooses whether to promise the gift as the
/// spell is cast, so the two outcomes are the modes of the spell.
/// CR 702.174b: the opponent gets the gift before the other effects.
fn into_the_flood_maw() -> CardDefinition {
    let returns = |kind: TargetKind, filters: Vec<Filter>| Effect::Bounce {
        target: chosen(
            FIRST_TARGET,
            vec![restricted(kind, ControllerFilter::Opponent, filters)],
        ),
    };
    let no_gift = Mode {
        label: NO_GIFT.into(),
        effect: ModeEffect::Fixed(returns(TargetKind::Creature, vec![])),
    };
    let gift = Mode {
        label: GIFT_PROMISED.into(),
        effect: ModeEffect::Fixed(Effect::Sequence(vec![
            TempoEffect::CreateTappedToken {
                token: Box::new(fish()),
                player: PlayerSpec::Opponent,
            }
            .into(),
            returns(TargetKind::Permanent, vec![not(card_type(CardType::Land))]),
        ])),
    };
    CardDefinition {
        name: "Into the Flood Maw".into(),
        oracle_id: "8cb36a67-9206-4665-a03f-64f52ba559c4".into(),
        mana_cost: Some(cost(&[U])),
        colors: vec![Color::Blue],
        card_types: vec![CardType::Instant],
        rules_text: FLOOD_MAW_TEXT.into(),
        casting: CastingRules {
            modes: Some(Modes {
                min: 1,
                max: 1,
                options: vec![no_gift, gift],
            }),
            ..Default::default()
        },
        ..Default::default()
    }
}
