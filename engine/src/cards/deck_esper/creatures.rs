use std::collections::BTreeMap;

use super::super::builders::{cost, filter, not, on_battlefield, triggered, vanilla, B, M1, W};
use super::texts::{KETRAMOSE_ID, KETRAMOSE_TEXT};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, Supertype};
use crate::game::continuous::{
    AffectedSelector, Layer, Modification, StaticCondition, StaticContinuous,
};
use crate::game::effect::extended::{ExtendedCondition, ExtendedFilter};
use crate::game::effect::{Condition, Effect, PlayerSpec, Value};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const KETRAMOSE_POWER: i32 = 4;
const KETRAMOSE_TOUGHNESS: i32 = 4;
const KETRAMOSE_EXILED_CARDS: u32 = 7;
const KETRAMOSE_TRIGGER: &str = "Whenever one or more cards are put into exile from graveyards and/or the battlefield during your turn, you draw a card and lose 1 life.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![ketramose()]
}

fn restriction(keyword: Keyword) -> StaticAbility {
    StaticContinuous {
        layer: Layer::Ability,
        affected: AffectedSelector::Source,
        modification: Modification::AddKeyword(keyword),
        condition: Some(StaticCondition::CardsInExileFewerThan(
            KETRAMOSE_EXILED_CARDS,
        )),
    }
    .into()
}

/// CR 603.2c: the last ability triggers once for all the cards that one
/// player action exiles.
/// CR 108.2b: a token is not a card.
fn ketramose() -> CardDefinition {
    let exiled = triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Exile,
        },
        vec![
            TriggerFilter::AnyOf(vec![
                TriggerFilter::FromZone(ZoneType::Graveyard),
                TriggerFilter::FromZone(ZoneType::Battlefield),
            ]),
            TriggerFilter::ObjectMatches(vec![not(filter(ExtendedFilter::Token))]),
            TriggerFilter::InterveningIf(Condition::Extended(ExtendedCondition::DuringYourTurn)),
            TriggerFilter::OncePerBatch,
        ],
        Effect::Sequence(vec![
            Effect::DrawCards {
                count: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            },
            Effect::LoseLife {
                amount: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            },
        ]),
        KETRAMOSE_TRIGGER,
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: KETRAMOSE_TEXT.into(),
        keywords: BTreeMap::from([
            (Keyword::Menace, ONE),
            (Keyword::Lifelink, ONE),
            (Keyword::Indestructible, ONE),
        ]),
        abilities: Abilities {
            triggered: on_battlefield(vec![exiled]),
            static_abilities: on_battlefield(vec![
                restriction(Keyword::CantAttack),
                restriction(Keyword::CantBlock),
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Ketramose, the New Dawn",
            KETRAMOSE_ID,
            cost(&[M1, W, B]),
            &[Color::White, Color::Black],
            KETRAMOSE_POWER,
            KETRAMOSE_TOUGHNESS,
            &["God"],
        )
    }
}
