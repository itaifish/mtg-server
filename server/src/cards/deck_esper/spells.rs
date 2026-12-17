use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, filter, instant, restricted, subtypes, FIRST_TARGET, M3, U, W,
};
use super::texts::{NO_MORE_LIES_ID, NO_MORE_LIES_TEXT, STRIX_SERENADE_ID, STRIX_SERENADE_TEXT};
use crate::game::ability::Abilities;
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::esper::EsperEffect;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::{ControllerFilter, TargetKind, TokenDefinition};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol};

const ONE: u32 = 1;
const BIRD_POWER: i32 = 2;
const BIRD_TOUGHNESS: i32 = 2;
const LIES_TAX: ManaSymbol = M3;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![no_more_lies(), strix_serenade()]
}

/// CR 111.4: a 2/2 blue Bird creature token with flying.
fn bird() -> TokenDefinition {
    TokenDefinition {
        name: "Bird".into(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Bird"]),
        colors: vec![Color::Blue],
        power: Some(BIRD_POWER),
        toughness: Some(BIRD_TOUGHNESS),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        abilities: Abilities::default(),
    }
}

fn no_more_lies() -> CardDefinition {
    CardDefinition {
        rules_text: NO_MORE_LIES_TEXT.into(),
        ..instant(
            "No More Lies",
            NO_MORE_LIES_ID,
            cost(&[W, U]),
            &[Color::White, Color::Blue],
            EsperEffect::CounterUnlessPaysExiling {
                spell: chosen(FIRST_TARGET, vec![TargetKind::Spell]),
                cost: cost(&[LIES_TAX]),
            }
            .into(),
        )
    }
}

fn strix_serenade() -> CardDefinition {
    let countered_types = filter(ExtendedFilter::AnyOf(vec![
        card_type(CardType::Artifact),
        card_type(CardType::Creature),
        card_type(CardType::Planeswalker),
    ]));
    let spell = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![countered_types],
    );
    CardDefinition {
        rules_text: STRIX_SERENADE_TEXT.into(),
        ..instant(
            "Strix Serenade",
            STRIX_SERENADE_ID,
            cost(&[U]),
            &[Color::Blue],
            EsperEffect::CounterThenControllerCreates {
                spell: chosen(FIRST_TARGET, vec![spell]),
                token: Box::new(bird()),
            }
            .into(),
        )
    }
}
