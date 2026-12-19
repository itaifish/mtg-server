use super::super::builders::{
    any_target, artifact, chosen, cost, on_battlefield, FIRST_TARGET, M0, M3, M4,
};
use super::super::deck_living_end::spells::suspend;
use super::texts::{
    GOBLIN_CHARBELCHER_ID, GOBLIN_CHARBELCHER_TEXT, LOTUS_BLOOM_ID, LOTUS_BLOOM_TEXT,
};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::CardDefinition;
use crate::game::effect::belcher::BelcherEffect;
use crate::game::mana::{Color, ManaProduction, ManaType};
use crate::game::zone::ZoneType;

const BLOOM_TIME_COUNTERS: u32 = 3;
const BLOOM_MANA: u32 = 3;
const COLORS: [Color; 5] = [
    Color::White,
    Color::Blue,
    Color::Black,
    Color::Red,
    Color::Green,
];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![lotus_bloom(), goblin_charbelcher()]
}

/// CR 202.1b: Lotus Bloom has no mana cost, so it is cast only through
/// suspend. The player picks the color by picking one of the five mana
/// abilities.
fn lotus_bloom() -> CardDefinition {
    let mana = COLORS
        .iter()
        .map(|color| {
            ActivatedAbility::mana(
                vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
                vec![ManaProduction::new(ManaType::from(*color), BLOOM_MANA)],
            )
        })
        .collect();
    let mut abilities = suspend(BLOOM_TIME_COUNTERS, cost(&[M0]));
    abilities.activated.insert(ZoneType::Battlefield, mana);
    CardDefinition {
        rules_text: LOTUS_BLOOM_TEXT.into(),
        mana_cost: None,
        abilities,
        ..artifact("Lotus Bloom", LOTUS_BLOOM_ID, cost(&[]))
    }
}

fn goblin_charbelcher() -> CardDefinition {
    let belch = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M3])), AbilityCost::TapSelf],
        BelcherEffect::RevealUntilLandDealDamage {
            target: chosen(FIRST_TARGET, any_target()),
        }
        .into(),
    );
    CardDefinition {
        rules_text: GOBLIN_CHARBELCHER_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![belch]),
            ..Default::default()
        },
        ..artifact("Goblin Charbelcher", GOBLIN_CHARBELCHER_ID, cost(&[M4]))
    }
}
