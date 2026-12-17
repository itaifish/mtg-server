use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, not, on_battlefield, restricted, statics, subtypes, FIRST_TARGET, G,
    M1, M2,
};
use super::texts::{
    COLLECTOR_OUPHE_ID, COLLECTOR_OUPHE_TEXT, GUERRILLA_GORILLA_ID, GUERRILLA_GORILLA_TEXT,
    SOULLESS_JAILER_ID, SOULLESS_JAILER_TEXT,
};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::continuous::{RampRule, RuleAbility};
use crate::game::effect::{ControllerFilter, Effect, TargetKind};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const OUPHE_SIZE: i32 = 2;
const GORILLA_SIZE: i32 = 2;
const JAILER_POWER: i32 = 0;
const JAILER_TOUGHNESS: i32 = 4;
const KEYWORD_INSTANCE: u32 = 1;
/// CR 110.4: the permanent card types.
const PERMANENT_TYPES: [CardType; 5] = [
    CardType::Artifact,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Land,
    CardType::Planeswalker,
];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![collector_ouphe(), guerrilla_gorilla(), soulless_jailer()]
}

/// CR 602.5
fn collector_ouphe() -> CardDefinition {
    let no_artifact_abilities: StaticAbility = RuleAbility::CantActivateAbilities {
        controller: ControllerFilter::Any,
        card_types: vec![CardType::Artifact],
        except_mana_abilities: false,
    }
    .into();
    CardDefinition {
        name: "Collector Ouphe".into(),
        oracle_id: COLLECTOR_OUPHE_ID.into(),
        mana_cost: Some(cost(&[M1, G])),
        colors: vec![Color::Green],
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Ouphe"]),
        power: Some(OUPHE_SIZE),
        toughness: Some(OUPHE_SIZE),
        rules_text: COLLECTOR_OUPHE_TEXT.into(),
        abilities: statics(vec![no_artifact_abilities]),
        ..Default::default()
    }
}

/// CR 602.5d: "Activate only as a sorcery."
fn guerrilla_gorilla() -> CardDefinition {
    let noncreature = || vec![not(card_type(CardType::Creature))];
    let destroy = ActivatedAbility::on_stack(
        vec![AbilityCost::SacrificeSelf],
        Effect::Destroy {
            target: chosen(
                FIRST_TARGET,
                vec![
                    restricted(TargetKind::Artifact, ControllerFilter::Any, noncreature()),
                    restricted(
                        TargetKind::Enchantment,
                        ControllerFilter::Any,
                        noncreature(),
                    ),
                ],
            ),
        },
    )
    .only_as_sorcery();
    CardDefinition {
        name: "Guerrilla Gorilla".into(),
        oracle_id: GUERRILLA_GORILLA_ID.into(),
        mana_cost: Some(cost(&[M1, G])),
        colors: vec![Color::Green],
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Ape", "Soldier", "Hero"]),
        power: Some(GORILLA_SIZE),
        toughness: Some(GORILLA_SIZE),
        rules_text: GUERRILLA_GORILLA_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![destroy]),
            ..Default::default()
        },
        keywords: BTreeMap::from([(Keyword::Reach, KEYWORD_INSTANCE)]),
        ..Default::default()
    }
}

/// CR 101.2: "can't" beats "can", so these stop reanimation and casting
/// from the graveyard or exile.
fn soulless_jailer() -> CardDefinition {
    let mut rules: Vec<StaticAbility> = PERMANENT_TYPES
        .into_iter()
        .map(|card_type| {
            RuleAbility::CantEnterFrom {
                card_types: vec![card_type],
                zones: vec![ZoneType::Graveyard],
            }
            .into()
        })
        .collect();
    rules.push(
        RuleAbility::Ramp(RampRule::CantCastNoncreatureFrom(vec![
            ZoneType::Graveyard,
            ZoneType::Exile,
        ]))
        .into(),
    );
    CardDefinition {
        name: "Soulless Jailer".into(),
        oracle_id: SOULLESS_JAILER_ID.into(),
        mana_cost: Some(cost(&[M2])),
        card_types: vec![CardType::Artifact, CardType::Creature],
        subtypes: subtypes(&["Phyrexian", "Golem"]),
        power: Some(JAILER_POWER),
        toughness: Some(JAILER_TOUGHNESS),
        rules_text: SOULLESS_JAILER_TEXT.into(),
        abilities: statics(rules),
        ..Default::default()
    }
}
