use std::collections::HashMap;

use super::super::builders::{card_type, cost, subtypes, B, M4};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const SALVAGE_TITAN: &str = "Salvage Titan";
/// "You may sacrifice three artifacts" and "Exile three artifact cards".
const ARTIFACTS_IN_COST: u32 = 3;
const POWER: i32 = 6;
const TOUGHNESS: i32 = 4;

pub(super) fn salvage_titan() -> CardDefinition {
    let return_to_hand = ActivatedAbility::on_stack(
        vec![AbilityCost::ExileFromGraveyard {
            count: ARTIFACTS_IN_COST,
            filters: vec![card_type(CardType::Artifact)],
        }],
        ExtendedEffect::ReturnSourceToHand {
            from: ZoneType::Graveyard,
        }
        .into(),
    );
    CardDefinition {
        name: SALVAGE_TITAN.into(),
        oracle_id: "823cd586-92db-4e44-ba1f-394b2404cafc".into(),
        mana_cost: Some(cost(&[M4, B, B])),
        colors: vec![Color::Black],
        card_types: vec![CardType::Artifact, CardType::Creature],
        subtypes: subtypes(&["Golem"]),
        power: Some(POWER),
        toughness: Some(TOUGHNESS),
        rules_text: "You may sacrifice three artifacts rather than pay this spell's mana cost.\nExile three artifact cards from your graveyard: Return this card from your graveyard to your hand.".into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::sacrifice(
                ARTIFACTS_IN_COST,
                vec![card_type(CardType::Artifact)],
            )],
            ..Default::default()
        },
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Graveyard, vec![return_to_hand])]),
            ..Default::default()
        },
        ..Default::default()
    }
}
