use std::collections::BTreeMap;

use super::super::builders::{
    card_type, cost, filter, on_battlefield, restricted, triggered, vanilla, B, FIRST_TARGET, M6,
};
use super::texts::{ARCHON_OF_CRUELTY_ID, ARCHON_OF_CRUELTY_TEXT};
use crate::game::ability::Abilities;
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ObjectAction};
use crate::game::effect::supplemental::{PermanentChoice, SupplementalEffect};
use crate::game::effect::{ControllerFilter, Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const ARCHON_SIZE: i32 = 6;
const ARCHON_LIFE: u32 = 3;
const ONE: u32 = 1;
const KEYWORD_INSTANCE: u32 = 1;
const ARCHON_TRIGGER: &str = "Whenever this creature enters or attacks, target opponent sacrifices a creature or planeswalker of their choice, discards a card, and loses 3 life. You draw a card and gain 3 life.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![archon_of_cruelty()]
}

/// CR 701.21a, 608.2c: the opponent does each part in the order written,
/// and a part they cannot do is skipped.
fn drain() -> Effect {
    let opponent = || PlayerSpec::TargetPlayer(FIRST_TARGET);
    let creature_or_planeswalker = filter(ExtendedFilter::AnyOf(vec![
        card_type(CardType::Creature),
        card_type(CardType::Planeswalker),
    ]));
    Effect::Sequence(vec![
        ExtendedEffect::DeclareTarget {
            index: FIRST_TARGET,
            kinds: vec![restricted(
                TargetKind::Player,
                ControllerFilter::Opponent,
                vec![],
            )],
        }
        .into(),
        SupplementalEffect::ChooseControlledPermanent {
            chooser: opponent(),
            candidates: PermanentChoice::Matching(vec![creature_or_planeswalker]),
            action: ObjectAction::Sacrifice,
        }
        .into(),
        Effect::Discard {
            count: Value::Constant(ONE),
            player: opponent(),
        },
        Effect::LoseLife {
            amount: Value::Constant(ARCHON_LIFE),
            player: opponent(),
        },
        Effect::DrawCards {
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
        Effect::GainLife {
            amount: Value::Constant(ARCHON_LIFE),
            player: PlayerSpec::Controller,
        },
    ])
}

/// CR 603.2: "enters or attacks" is one ability with two trigger events,
/// written here as one triggered ability for each event.
fn archon_of_cruelty() -> CardDefinition {
    let enters = triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::IsSelf],
        drain(),
        ARCHON_TRIGGER,
    );
    let attacks = triggered(
        TriggerEvent::Attacks,
        vec![TriggerFilter::SourceAttacks],
        drain(),
        ARCHON_TRIGGER,
    );
    CardDefinition {
        rules_text: ARCHON_OF_CRUELTY_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flying, KEYWORD_INSTANCE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters, attacks]),
            ..Default::default()
        },
        ..vanilla(
            "Archon of Cruelty",
            ARCHON_OF_CRUELTY_ID,
            cost(&[M6, B, B]),
            &[Color::Black],
            ARCHON_SIZE,
            ARCHON_SIZE,
            &["Archon"],
        )
    }
}
