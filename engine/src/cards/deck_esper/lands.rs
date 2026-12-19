use super::super::builders::on_battlefield;
use super::texts::{RIVER_OF_TEARS_ID, RIVER_OF_TEARS_TEXT};
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::ExtendedCondition;
use crate::game::effect::Condition;
use crate::game::mana::ManaType;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![river_of_tears()]
}

/// CR 305.1, 614.1a: "add {B} instead" replaces the {U}. The land has one
/// ability for each outcome, and only the one that matches the turn can be
/// activated.
fn river_of_tears() -> CardDefinition {
    let played_land = Condition::Extended(ExtendedCondition::PlayedLandThisTurn);
    let no_land = Condition::Extended(ExtendedCondition::Not(Box::new(played_land.clone())));
    let blue = ActivatedAbility::tap_for(ManaType::Blue).only_if(no_land);
    let black = ActivatedAbility::tap_for(ManaType::Black).only_if(played_land);
    CardDefinition {
        name: "River of Tears".into(),
        oracle_id: RIVER_OF_TEARS_ID.into(),
        card_types: vec![CardType::Land],
        rules_text: RIVER_OF_TEARS_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![blue, black]),
            ..Default::default()
        },
        ..Default::default()
    }
}
