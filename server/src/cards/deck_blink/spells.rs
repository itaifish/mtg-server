use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, instant, not, restricted, sorcery, B, FIRST_TARGET, M2, W,
};
use super::super::deck_rakdos::cycling;
use crate::game::ability::AbilityCost;
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;

const ONE: u32 = 1;
const PEST_CONTROL_MANA_VALUE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![ephemerate(), pest_control()]
}

/// CR 702.88a: rebound exiles the spell as it resolves if it was cast
/// from a hand, and offers a free cast at the next upkeep.
fn ephemerate() -> CardDefinition {
    let your_creature = restricted(TargetKind::Creature, ControllerFilter::You, vec![]);
    CardDefinition {
        rules_text: "Exile target creature you control, then return it to the battlefield under its owner's control.\nRebound (If you cast this spell from your hand, exile it as it resolves. At the beginning of your next upkeep, you may cast this card from exile without paying its mana cost.)".into(),
        keywords: BTreeMap::from([(Keyword::Rebound, ONE)]),
        ..instant(
            "Ephemerate",
            "0fd57894-b917-41c8-a394-360d1d31b236",
            cost(&[W]),
            &[Color::White],
            BlinkEffect::Flicker {
                target: chosen(FIRST_TARGET, vec![your_creature]),
            }
            .into(),
        )
    }
}

fn pest_control() -> CardDefinition {
    let small_nonland = Selector::Permanents {
        controller: ControllerFilter::Any,
        filters: vec![
            not(card_type(CardType::Land)),
            Filter::ManaValueLessOrEqual(PEST_CONTROL_MANA_VALUE),
        ],
    };
    let draw = Effect::DrawCards {
        count: Value::Constant(ONE),
        player: PlayerSpec::Controller,
    };
    CardDefinition {
        rules_text: "Destroy all nonland permanents with mana value 1 or less.\nCycling {2} ({2}, Discard this card: Draw a card.)".into(),
        abilities: cycling(AbilityCost::Mana(cost(&[M2])), draw),
        ..sorcery(
            "Pest Control",
            "072db429-3838-42ba-89b6-e26cbce22af9",
            cost(&[W, B]),
            &[Color::White, Color::Black],
            Effect::Destroy {
                target: TargetSpec::Each(small_nonland),
            },
        )
    }
}
