use std::collections::BTreeMap;

use super::super::builders::{cost, on_battlefield, subtypes, triggered, M1, R};
use super::super::deck_affinity::{equip, equipment, equipped_gets, equipped_has};
use crate::game::ability::Abilities;
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::tempo::TempoEffect;
use crate::game::effect::TokenDefinition;
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;

const MONK: &str = "Monk";
const ONE: u32 = 1;
/// Flurry: "your second spell each turn".
const FLURRY_SPELL: u32 = 2;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![cori_steel_cutter()]
}

/// A 1/1 white Monk creature token with prowess.
pub(crate) fn monk() -> TokenDefinition {
    TokenDefinition {
        name: MONK.into(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&[MONK]),
        colors: vec![Color::White],
        power: Some(1),
        toughness: Some(1),
        keywords: BTreeMap::from([(Keyword::Prowess, ONE)]),
        abilities: Abilities::default(),
    }
}

fn cori_steel_cutter() -> CardDefinition {
    let flurry = triggered(
        TriggerEvent::SpellCast,
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::SpellNumberThisTurn(FLURRY_SPELL),
        ],
        TempoEffect::CreateTokenMayAttachSource {
            token: Box::new(monk()),
        }
        .into(),
        "Flurry — Whenever you cast your second spell each turn, create a 1/1 white Monk creature token with prowess. You may attach this Equipment to it.",
    );
    CardDefinition {
        rules_text: "Equipped creature gets +1/+1 and has trample and haste.\nFlurry — Whenever you cast your second spell each turn, create a 1/1 white Monk creature token with prowess. You may attach this Equipment to it. (Whenever you cast a noncreature spell, the token gets +1/+1 until end of turn.)\nEquip {1}{R}".into(),
        colors: vec![Color::Red],
        abilities: Abilities {
            activated: on_battlefield(vec![equip(cost(&[M1, R]))]),
            triggered: on_battlefield(vec![flurry]),
            static_abilities: on_battlefield(vec![
                equipped_gets(1, 1),
                equipped_has(Keyword::Trample),
                equipped_has(Keyword::Haste),
            ]),
        },
        ..equipment(
            "Cori-Steel Cutter",
            "46b1a169-bc32-47bf-b379-fa0c3d13878f",
            cost(&[M1, R]),
        )
    }
}
