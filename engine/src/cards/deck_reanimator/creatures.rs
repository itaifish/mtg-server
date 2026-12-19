use std::collections::BTreeMap;

use super::super::builders::{
    card_type, cost, enters, not, on_battlefield, subtypes, vanilla, B, G, M1, M2, M3, M4, U, W,
};
use super::texts::*;
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::effect::reanimator::ReanimatorEffect;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::{CopyException, EventModification, TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const GRISELBRAND_LIFE: u32 = 7;
const GRISELBRAND_DRAW: u32 = 7;
const FALLAJI_MILL: u32 = 3;
const ATRAXA_REVEAL: u32 = 10;
const SPIDER_MAN_SIZE: i32 = 4;
const SPIDER_MAN: &str = "Superior Spider-Man";
const ATRAXA_TRIGGER: &str = "When Atraxa enters, reveal the top ten cards of your library. For each card type, you may put a card of that type from among the revealed cards into your hand. Put the rest on the bottom of your library in a random order.";
const SPIDER_MAN_TYPES: [&str; 3] = ["Spider", "Human", "Hero"];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        griselbrand(),
        fallaji_archaeologist(),
        atraxa(),
        superior_spider_man(),
    ]
}

fn keywords(list: &[Keyword]) -> BTreeMap<Keyword, u32> {
    list.iter().map(|keyword| (keyword.clone(), ONE)).collect()
}

fn legendary(mut card: CardDefinition) -> CardDefinition {
    card.supertypes = vec![Supertype::Legendary];
    card
}

fn griselbrand() -> CardDefinition {
    let draw = ActivatedAbility::on_stack(
        vec![AbilityCost::PayLife(GRISELBRAND_LIFE)],
        Effect::DrawCards {
            count: Value::Constant(GRISELBRAND_DRAW),
            player: PlayerSpec::Controller,
        },
    );
    legendary(CardDefinition {
        rules_text: GRISELBRAND_TEXT.into(),
        keywords: keywords(&[Keyword::Flying, Keyword::Lifelink]),
        abilities: Abilities {
            activated: on_battlefield(vec![draw]),
            ..Default::default()
        },
        ..vanilla(
            "Griselbrand",
            GRISELBRAND_ID,
            cost(&[M4, B, B, B, B]),
            &[Color::Black],
            7,
            7,
            &["Demon"],
        )
    })
}

fn fallaji_archaeologist() -> CardDefinition {
    let mill = enters(
        ReanimatorEffect::MillMayTakeElseCounter {
            count: FALLAJI_MILL,
            filters: vec![
                not(card_type(CardType::Creature)),
                not(card_type(CardType::Land)),
            ],
        }
        .into(),
        FALLAJI_TEXT,
    );
    CardDefinition {
        rules_text: FALLAJI_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![mill]),
            ..Default::default()
        },
        ..vanilla(
            "Fallaji Archaeologist",
            FALLAJI_ID,
            cost(&[M1, U]),
            &[Color::Blue],
            0,
            3,
            &["Human", "Scout"],
        )
    }
}

fn atraxa() -> CardDefinition {
    let reveal = enters(
        ReanimatorEffect::RevealKeepOneOfEachType {
            count: ATRAXA_REVEAL,
        }
        .into(),
        ATRAXA_TRIGGER,
    );
    legendary(CardDefinition {
        rules_text: ATRAXA_TEXT.into(),
        keywords: keywords(&[
            Keyword::Flying,
            Keyword::Vigilance,
            Keyword::Deathtouch,
            Keyword::Lifelink,
        ]),
        abilities: Abilities {
            triggered: on_battlefield(vec![reveal]),
            ..Default::default()
        },
        ..vanilla(
            "Atraxa, Grand Unifier",
            ATRAXA_ID,
            cost(&[M3, G, W, U, B]),
            &[Color::Green, Color::White, Color::Blue, Color::Black],
            7,
            7,
            &["Phyrexian", "Angel"],
        )
    })
}

/// CR 707.9b: the name, the 4/4 and the creature types are exceptions to
/// the copy, so they are copiable values of the creature. CR 603.12: "When
/// you do, exile that card" is a reflexive triggered ability.
fn superior_spider_man() -> CardDefinition {
    let mind_swap = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersAsCreatureCopy {
            from: ZoneType::Graveyard,
            except: CopyException {
                name: SPIDER_MAN.into(),
                power: SPIDER_MAN_SIZE,
                toughness: SPIDER_MAN_SIZE,
                extra_subtypes: subtypes(&SPIDER_MAN_TYPES),
            },
        },
        is_self_replacement: true,
    };
    legendary(CardDefinition {
        rules_text: SPIDER_MAN_TEXT.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![mind_swap]),
            ..Default::default()
        },
        ..vanilla(
            SPIDER_MAN,
            SPIDER_MAN_ID,
            cost(&[M2, U, B]),
            &[Color::Blue, Color::Black],
            SPIDER_MAN_SIZE,
            SPIDER_MAN_SIZE,
            &SPIDER_MAN_TYPES,
        )
    })
}
