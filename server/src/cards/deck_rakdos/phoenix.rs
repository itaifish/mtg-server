use std::collections::BTreeMap;

use super::super::builders::{cost, on_battlefield, R};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{
    AffectedSelector, Layer, Modification, StaticCondition, StaticContinuous,
};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const BESTOW_EVIDENCE: u32 = 6;
const ENCHANTED_BONUS: i32 = 2;
const ONE: u32 = 1;
const AURA: &str = "Aura";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![detectives_phoenix()]
}

/// CR 702.103a: bestow is an alternative cost. The spell is an Aura
/// enchantment, and the card is an enchantment creature in every other
/// zone.
fn detectives_phoenix() -> CardDefinition {
    let attached = StaticCondition::SourceIsAttached;
    let aura_types = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Source,
        modification: Modification::SetTypes {
            card_types: Some(vec![CardType::Enchantment]),
            subtypes: Some(vec![AURA.into()]),
            supertypes: None,
        },
        condition: Some(attached.clone()),
    };
    let enchanted_creature = |layer, modification| StaticContinuous {
        layer,
        affected: AffectedSelector::AttachedTo,
        modification,
        condition: Some(attached.clone()),
    };
    CardDefinition {
        rules_text: "Bestow—{R}, Collect evidence 6. (To pay this bestow cost, pay {R} and exile cards with total mana value 6 or greater from your graveyard.)\nFlying, haste\nEnchanted creature gets +2/+2 and has flying and haste.\nYou may cast this card from your graveyard using its bestow ability.".into(),
        card_types: vec![CardType::Enchantment, CardType::Creature],
        keywords: BTreeMap::from([(Keyword::Flying, ONE), (Keyword::Haste, ONE)]),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![
                StaticAbility::Continuous(aura_types),
                StaticAbility::Continuous(enchanted_creature(
                    Layer::PowerToughnessC,
                    Modification::ModifyPT {
                        power: ENCHANTED_BONUS,
                        toughness: ENCHANTED_BONUS,
                    },
                )),
                StaticAbility::Continuous(enchanted_creature(
                    Layer::Ability,
                    Modification::AddKeyword(Keyword::Flying),
                )),
                StaticAbility::Continuous(enchanted_creature(
                    Layer::Ability,
                    Modification::AddKeyword(Keyword::Haste),
                )),
            ]),
            ..Default::default()
        },
        casting: CastingRules {
            bestow: true,
            alternative_costs: vec![
                AlternativeCost::bestow(cost(&[R]), ZoneType::Hand, BESTOW_EVIDENCE),
                AlternativeCost::bestow(cost(&[R]), ZoneType::Graveyard, BESTOW_EVIDENCE),
            ],
            ..Default::default()
        },
        ..super::super::builders::vanilla(
            "Detective's Phoenix",
            "52c3fe55-74ee-44cb-b62b-dc6c5dfdc33e",
            cost(&[super::super::builders::M2, R]),
            &[Color::Red],
            2,
            2,
            &["Phoenix"],
        )
    }
}
