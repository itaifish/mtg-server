use std::collections::BTreeMap;

use super::super::builders::{
    card, card_type, chosen, cost, enters, not, on_battlefield, restricted, subtypes, FIRST_TARGET,
    M5, W,
};
use super::texts::{GUILDPACT_ID, GUILDPACT_TEXT, LEYLINE_BINDING_ID, LEYLINE_BINDING_TEXT};
use crate::game::ability::{Abilities, BASIC_LAND_TYPES};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::CastingRules;
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Layer, Modification, StaticContinuous,
};
use crate::game::effect::domain::DomainEffect;
use crate::game::effect::extended::ExtendedValue;
use crate::game::effect::{ControllerFilter, TargetKind, Value};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol};

const ONE: u32 = 1;
const BINDING_TRIGGER: &str = "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield.";
/// {G/W}{G/U}{B/G}{R/G}
const GUILDPACT_COST: [ManaSymbol; 4] = [
    ManaSymbol::Hybrid(Color::Green, Color::White),
    ManaSymbol::Hybrid(Color::Green, Color::Blue),
    ManaSymbol::Hybrid(Color::Black, Color::Green),
    ManaSymbol::Hybrid(Color::Red, Color::Green),
];
/// CR 105.1
const ALL_COLORS: [Color; 5] = [
    Color::White,
    Color::Blue,
    Color::Black,
    Color::Red,
    Color::Green,
];

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![leyline_binding(), leyline_of_the_guildpact()]
}

fn leyline_binding() -> CardDefinition {
    let target = restricted(
        TargetKind::Permanent,
        ControllerFilter::Opponent,
        vec![not(card_type(CardType::Land))],
    );
    let exile = enters(
        DomainEffect::ExileUntilSourceLeaves {
            target: chosen(FIRST_TARGET, vec![target]),
            source: None,
        }
        .into(),
        BINDING_TRIGGER,
    );
    CardDefinition {
        colors: vec![Color::White],
        rules_text: LEYLINE_BINDING_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flash, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![exile]),
            ..Default::default()
        },
        casting: CastingRules {
            generic_reduction: Some(Value::Extended(ExtendedValue::Domain)),
            ..Default::default()
        },
        ..card(
            CardType::Enchantment,
            "Leyline Binding",
            LEYLINE_BINDING_ID,
            cost(&[M5, W]),
        )
    }
}

/// CR 613.1d, 613.1e: the land types are added in layer 4 and the colors
/// are set in layer 5. CR 305.6: each added type brings its mana ability.
fn leyline_of_the_guildpact() -> CardDefinition {
    let all_colors = StaticContinuous {
        layer: Layer::Color,
        affected: AffectedSelector::Matching {
            controller: ControllerFilter::You,
            filters: vec![not(card_type(CardType::Land))],
        },
        modification: Modification::SetColors(ALL_COLORS.to_vec()),
        condition: None,
    };
    let every_basic_type = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Filter(AffectedFilter {
            controller: ControllerFilter::You,
            card_types: vec![CardType::Land],
            subtypes: vec![],
            supertypes: vec![],
            excluded_supertypes: vec![],
            exclude_source: false,
        }),
        modification: Modification::AddTypes {
            card_types: vec![],
            subtypes: subtypes(&BASIC_LAND_TYPES),
            supertypes: vec![],
        },
        condition: None,
    };
    CardDefinition {
        colors: ALL_COLORS.to_vec(),
        rules_text: GUILDPACT_TEXT.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![all_colors.into(), every_basic_type.into()]),
            ..Default::default()
        },
        casting: CastingRules {
            opening_hand_battlefield: true,
            ..Default::default()
        },
        ..card(
            CardType::Enchantment,
            "Leyline of the Guildpact",
            GUILDPACT_ID,
            cost(&GUILDPACT_COST),
        )
    }
}
