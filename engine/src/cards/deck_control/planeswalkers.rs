use super::super::builders::{
    card_type, chosen, cost, not, on_battlefield, subtypes, FIRST_TARGET, M1, U, W,
};
use crate::game::ability::{Abilities, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::continuous::{ControlRule, RuleAbility};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::mana::Color;

const NARSET_LOYALTY: u32 = 5;
const NARSET_DRAW_LIMIT: u32 = 1;
const NARSET_LOOK: u32 = 4;
const TEFERI_LOYALTY: u32 = 4;
const ONE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![narset(), teferi()]
}

fn rule(rule: ControlRule) -> StaticAbility {
    RuleAbility::from(rule).into()
}

fn narset() -> CardDefinition {
    let look = ActivatedAbility::loyalty(
        -2,
        ControlEffect::LookAtTopMayTake {
            count: NARSET_LOOK,
            filters: vec![
                not(card_type(CardType::Creature)),
                not(card_type(CardType::Land)),
            ],
        }
        .into(),
    );
    CardDefinition {
        name: "Narset, Parter of Veils".into(),
        oracle_id: "ab26fbe2-e808-48b9-8d0d-3fbb6c3d554f".into(),
        mana_cost: Some(cost(&[M1, U, U])),
        colors: vec![Color::Blue],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Narset"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(NARSET_LOYALTY),
        rules_text: "Each opponent can't draw more than one card each turn.\n−2: Look at the top four cards of your library. You may reveal a noncreature, nonland card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![look]),
            static_abilities: on_battlefield(vec![rule(ControlRule::OpponentsDrawLimit(
                NARSET_DRAW_LIMIT,
            ))]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn teferi() -> CardDefinition {
    let flash_sorceries =
        ActivatedAbility::loyalty(1, ControlEffect::MayCastSorceriesAsFlash.into());
    let bounce = ActivatedAbility::loyalty(
        -3,
        Effect::Sequence(vec![
            Effect::Bounce {
                target: chosen(
                    FIRST_TARGET,
                    vec![
                        TargetKind::Artifact,
                        TargetKind::Creature,
                        TargetKind::Enchantment,
                    ],
                ),
            },
            Effect::DrawCards {
                count: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            },
        ]),
    )
    .optional_target();
    CardDefinition {
        name: "Teferi, Time Raveler".into(),
        oracle_id: "ae7604bb-4818-45a3-960c-cf3d83f15964".into(),
        mana_cost: Some(cost(&[M1, W, U])),
        colors: vec![Color::Blue, Color::White],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Teferi"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(TEFERI_LOYALTY),
        rules_text: "Each opponent can cast spells only any time they could cast a sorcery.\n+1: Until your next turn, you may cast sorcery spells as though they had flash.\n−3: Return up to one target artifact, creature, or enchantment to its owner's hand. Draw a card.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![flash_sorceries, bounce]),
            static_abilities: on_battlefield(vec![rule(ControlRule::OpponentsCastOnlyAsSorcery)]),
            ..Default::default()
        },
        ..Default::default()
    }
}
