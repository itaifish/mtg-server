use std::collections::{BTreeMap, HashMap};

use super::super::builders::{cost, vanilla, B, M1, M3, M5};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, SWAMP};
use crate::game::card::CardDefinition;
use crate::game::effect::{Effect, LibraryFilter, PlayerSpec, Value};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const WRAITH_CYCLING_LIFE: u32 = 2;
const TROLL_MINIMUM_BLOCKERS: u32 = 3;
const ONE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![street_wraith(), troll_of_khazad_dum()]
}

/// CR 702.29a: cycling functions only while the card is in a hand.
/// "Cycling [cost]" means "[Cost], Discard this card: Draw a card."
pub(in crate::cards) fn cycling(cycling_cost: AbilityCost, effect: Effect) -> Abilities {
    let ability = ActivatedAbility::on_stack(vec![cycling_cost, AbilityCost::DiscardSelf], effect);
    Abilities {
        activated: HashMap::from([(ZoneType::Hand, vec![ability])]),
        ..Default::default()
    }
}

fn street_wraith() -> CardDefinition {
    CardDefinition {
        rules_text: "Swampwalk (This creature can't be blocked as long as defending player controls a Swamp.)\nCycling—Pay 2 life. (Pay 2 life, Discard this card: Draw a card.)".into(),
        keywords: BTreeMap::from([(Keyword::Landwalk(SWAMP.into()), ONE)]),
        abilities: cycling(
            AbilityCost::PayLife(WRAITH_CYCLING_LIFE),
            Effect::DrawCards {
                count: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            },
        ),
        ..vanilla(
            "Street Wraith",
            "bd7867f4-4f58-49c2-9c24-a124dfdb506d",
            cost(&[M3, B, B]),
            &[Color::Black],
            3,
            4,
            &["Wraith"],
        )
    }
}

/// CR 702.29e: swampcycling searches for a Swamp card in place of the draw.
fn troll_of_khazad_dum() -> CardDefinition {
    let search = Effect::SearchLibrary {
        filter: LibraryFilter {
            any_subtypes: vec![SWAMP.into()],
            ..Default::default()
        },
        destination: ZoneType::Hand,
        count: ONE,
        reveal: true,
        tapped: false,
        shuffle: true,
    };
    CardDefinition {
        rules_text: "This creature can't be blocked except by three or more creatures.\nSwampcycling {1} ({1}, Discard this card: Search your library for a Swamp card, reveal it, put it into your hand, then shuffle.)".into(),
        keywords: BTreeMap::from([(Keyword::BlockedOnlyByAtLeast(TROLL_MINIMUM_BLOCKERS), ONE)]),
        abilities: cycling(AbilityCost::Mana(cost(&[M1])), search),
        ..vanilla(
            "Troll of Khazad-dûm",
            "222fd9fc-7af4-4269-bbb9-cd7b8ac029bd",
            cost(&[M5, B]),
            &[Color::Black],
            6,
            5,
            &["Troll"],
        )
    }
}
