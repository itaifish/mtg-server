use super::super::builders::{
    any_target, artifact, chosen, cost, enters_with, filter, on_battlefield, triggered, vanilla,
    M1, M2, R,
};
use crate::game::ability::{
    noncreature_spell_cast, Abilities, AbilityCost, ActivatedAbility, StaticAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::continuous::{RuleAbility, SpellFilter};
use crate::game::counter::CounterType;
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::extended::{
    ExtendedCondition, ExtendedEffect, ExtendedFilter, ExtendedValue,
};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetSpec, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::Color;

const TALENT_ORACLE_ID: &str = "ea734863-5793-49d6-b10e-109432aec0a3";
const RUBY_ORACLE_ID: &str = "0c367958-729e-416d-988b-098e90e7a1fd";
const RAL_ORACLE_ID: &str = "16d40f56-691b-42a7-a5ab-157568921e03";
const CLASS_LEVEL_ONE: u32 = 1;
const CLASS_LEVEL_TWO: u32 = 2;
const CLASS_LEVEL_THREE: u32 = 3;
const RAL_LOYALTY: u32 = 2;
const RAL_DAMAGE: u32 = 2;
const RAL_EXILE_COUNT: u32 = 8;
const RAL_LOST_FLIP_DAMAGE: u32 = 1;
const COST_REDUCTION: u32 = 1;
const DAMAGE_BONUS: u32 = 2;
const ONE: u32 = 1;
/// CR 601.2c: "among one or two targets".
const RAL_FEWEST_TARGETS: usize = 1;
const RAL_MOST_TARGETS: usize = 2;
const RAL_POWER: i32 = 1;
const RAL_TOUGHNESS: i32 = 3;
const RAL_PLUS: i32 = 1;
const RAL_MINUS: i32 = -2;
const RAL_ULTIMATE: i32 = -8;
const CLASS: &str = "Class";
const RAL_SUBTYPE: &str = "Ral";
const RAL_CREATURE_TYPES: [&str; 2] = ["Human", "Wizard"];
const TALENT_LOOT_TEXT: &str =
    "Whenever you cast a noncreature spell, you may discard a card. If you do, draw a card.";
const RAL_FLIP_TEXT: &str =
    "Whenever you cast an instant or sorcery spell during your turn, flip a coin.";
const RAL_TRANSFORM_PROMPT: &str =
    "You won the flip. Exile Ral and return him to the battlefield transformed?";

const TALENT_TEXT: &str = "(Gain the next level as a sorcery to add its ability.)\nWhenever you cast a noncreature spell, you may discard a card. If you do, draw a card.\n{2}{R}: Level 2\nNoncreature spells you cast cost {1} less to cast.\n{2}{R}: Level 3\nIf a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead.";
const RUBY_TEXT: &str = "Red spells you cast cost {1} less to cast.";
const RAL_TEXT: &str = "Instant and sorcery spells you cast cost {1} less to cast.\nWhenever you cast an instant or sorcery spell during your turn, flip a coin. If you lose the flip, Ral deals 1 damage to you. If you win the flip, you may exile Ral. If you do, return him to the battlefield transformed under his owner's control.";
const RAL_BACK_TEXT: &str = "Ral enters with an additional loyalty counter on him for each instant and sorcery spell you've cast this turn.\n+1: Until your next turn, instant and sorcery spells you cast cost {1} less to cast.\n−2: Ral deals 2 damage divided as you choose among one or two targets. Draw a card if you control a blue permanent other than Ral.\n−8: Exile the top eight cards of your library. You may cast instant and sorcery spells from among them this turn without paying their mana costs.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![artists_talent(), ruby_medallion(), ral_monsoon_mage()]
}

fn noncreature_spell_filter() -> SpellFilter {
    SpellFilter::yours().without_types(&[CardType::Creature])
}

fn instant_or_sorcery_filter() -> SpellFilter {
    SpellFilter::yours().with_types(&[CardType::Instant, CardType::Sorcery])
}

fn artists_talent() -> CardDefinition {
    let may_loot: Effect = ExtendedEffect::May {
        effect: ExtendedEffect::DiscardThenDraw {
            discard: ONE,
            draw: ONE,
            token: None,
        }
        .into(),
        description: TALENT_LOOT_TEXT.into(),
    }
    .into();
    let trigger = triggered(
        TriggerEvent::SpellCast,
        noncreature_spell_cast(),
        may_loot,
        TALENT_LOOT_TEXT,
    );
    let level_two = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2, R]))],
        ComboEffect::GainClassLevel.into(),
    )
    .only_as_sorcery()
    .only_if(Condition::Extended(ExtendedCondition::ClassLevelIs(
        CLASS_LEVEL_ONE,
    )));
    let level_three = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2, R]))],
        ComboEffect::GainClassLevel.into(),
    )
    .only_as_sorcery()
    .only_if(Condition::Extended(ExtendedCondition::ClassLevelIs(
        CLASS_LEVEL_TWO,
    )));
    let level_two_rule = RuleAbility::AtClassLevel {
        level: CLASS_LEVEL_TWO,
        rule: Box::new(RuleAbility::SpellsCostLess {
            spells: noncreature_spell_filter(),
            amount: COST_REDUCTION,
        }),
    };
    let level_three_rule = RuleAbility::AtClassLevel {
        level: CLASS_LEVEL_THREE,
        rule: Box::new(RuleAbility::NoncombatDamageBonus {
            amount: DAMAGE_BONUS,
        }),
    };
    CardDefinition {
        name: "Artist's Talent".into(),
        oracle_id: TALENT_ORACLE_ID.into(),
        mana_cost: Some(cost(&[M1, R])),
        colors: vec![Color::Red],
        card_types: vec![CardType::Enchantment],
        subtypes: vec![CLASS.into()],
        rules_text: TALENT_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![level_two, level_three]),
            triggered: on_battlefield(vec![trigger]),
            static_abilities: on_battlefield(vec![
                StaticAbility::from(level_two_rule),
                StaticAbility::from(level_three_rule),
            ]),
        },
        ..Default::default()
    }
}

fn ruby_medallion() -> CardDefinition {
    let rule = RuleAbility::SpellsCostLess {
        spells: SpellFilter::yours().with_colors(&[Color::Red]),
        amount: COST_REDUCTION,
    };
    CardDefinition {
        rules_text: RUBY_TEXT.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![rule.into()]),
            ..Default::default()
        },
        ..artifact("Ruby Medallion", RUBY_ORACLE_ID, cost(&[M2]))
    }
}

fn ral_monsoon_mage() -> CardDefinition {
    let cost_rule = RuleAbility::SpellsCostLess {
        spells: instant_or_sorcery_filter(),
        amount: COST_REDUCTION,
    };
    let instant_or_sorcery = filter(ExtendedFilter::AnyOf(vec![
        filter(ExtendedFilter::CardType(CardType::Instant)),
        filter(ExtendedFilter::CardType(CardType::Sorcery)),
    ]));
    let won: Effect = ExtendedEffect::May {
        effect: ExtendedEffect::ExileAndReturnTransformed {
            target: TargetSpec::Source,
        }
        .into(),
        description: RAL_TRANSFORM_PROMPT.into(),
    }
    .into();
    let lost: Effect = ExtendedEffect::DamagePlayers {
        amount: Value::Constant(RAL_LOST_FLIP_DAMAGE),
        player: PlayerSpec::Controller,
    }
    .into();
    let flip = ComboEffect::FlipCoin {
        won: Box::new(won),
        lost: Box::new(lost),
    };
    let trigger = triggered(
        TriggerEvent::SpellCast,
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::InterveningIf(Condition::Extended(ExtendedCondition::DuringYourTurn)),
            TriggerFilter::ObjectMatches(vec![instant_or_sorcery]),
        ],
        flip.into(),
        RAL_FLIP_TEXT,
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: RAL_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![trigger]),
            static_abilities: on_battlefield(vec![cost_rule.into()]),
            ..Default::default()
        },
        back_face: Some(Box::new(ral_leyline_prodigy())),
        ..vanilla(
            "Ral, Monsoon Mage",
            RAL_ORACLE_ID,
            cost(&[M1, R]),
            &[Color::Red],
            RAL_POWER,
            RAL_TOUGHNESS,
            &RAL_CREATURE_TYPES,
        )
    }
}

fn ral_leyline_prodigy() -> CardDefinition {
    let plus_one = ActivatedAbility::loyalty(
        RAL_PLUS,
        ComboEffect::SpellsCostLessUntilNextTurn {
            card_types: vec![CardType::Instant, CardType::Sorcery],
            amount: COST_REDUCTION,
        }
        .into(),
    );
    let divided = Effect::Sequence(vec![
        ComboEffect::DividedDamageAmong {
            amount: RAL_DAMAGE,
            fewest: RAL_FEWEST_TARGETS,
            targets: (0..RAL_MOST_TARGETS)
                .map(|index| chosen(index, any_target()))
                .collect(),
        }
        .into(),
        Effect::Conditional {
            condition: Condition::Extended(ExtendedCondition::ControlPermanentOtherThanSource {
                selector: Selector::Permanents {
                    controller: ControllerFilter::You,
                    filters: vec![Filter::HasColor(Color::Blue)],
                },
            }),
            then_effect: Box::new(Effect::DrawCards {
                count: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            }),
            else_effect: None,
        },
    ]);
    let minus_two = ActivatedAbility::loyalty(RAL_MINUS, divided);
    let minus_eight = ActivatedAbility::loyalty(
        RAL_ULTIMATE,
        ComboEffect::ExileTopMayCastFree {
            count: RAL_EXILE_COUNT,
            card_types: vec![CardType::Instant, CardType::Sorcery],
        }
        .into(),
    );
    let enters_with_loyalty = enters_with(
        CounterType::Loyalty,
        Value::Extended(ExtendedValue::InstantsAndSorceriesCastThisTurn),
    );
    CardDefinition {
        name: "Ral, Leyline Prodigy".into(),
        oracle_id: RAL_ORACLE_ID.into(),
        colors: vec![Color::Red],
        card_types: vec![CardType::Planeswalker],
        subtypes: vec![RAL_SUBTYPE.into()],
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(RAL_LOYALTY),
        rules_text: RAL_BACK_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![plus_one, minus_two, minus_eight]),
            static_abilities: on_battlefield(vec![enters_with_loyalty]),
            ..Default::default()
        },
        ..Default::default()
    }
}
