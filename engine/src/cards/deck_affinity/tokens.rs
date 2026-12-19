use std::collections::BTreeMap;

use super::super::builders::{any_target, chosen, on_battlefield, subtypes, FIRST_TARGET};
use super::your_artifacts;
use crate::game::ability::{Abilities, StaticAbility, TriggeredAbility};
use crate::game::card::CardType;
use crate::game::continuous::{AffectedSelector, Layer, Modification, StaticContinuous};
use crate::game::effect::{Effect, TokenDefinition, Value};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::zone::ZoneType;

const DRONE: &str = "Drone";
const MUNITIONS: &str = "Munitions";
const CONSTRUCT: &str = "Construct";
const MUNITIONS_DAMAGE: u32 = 2;

/// Pinnacle Emissary: a 1/1 colorless Drone artifact creature token with
/// flying and "This token can block only creatures with flying."
pub(crate) fn drone() -> TokenDefinition {
    TokenDefinition {
        name: DRONE.into(),
        card_types: vec![CardType::Artifact, CardType::Creature],
        subtypes: subtypes(&[DRONE]),
        colors: vec![],
        power: Some(1),
        toughness: Some(1),
        keywords: BTreeMap::from([(Keyword::Flying, 1), (Keyword::CanBlockOnlyFlyers, 1)]),
        abilities: Abilities::default(),
    }
}

/// Weapons Manufacturing: a colorless artifact token named Munitions with
/// "When this token leaves the battlefield, it deals 2 damage to any
/// target."
pub(super) fn munitions() -> TokenDefinition {
    let leaves = TriggeredAbility {
        trigger: TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        effect: Effect::DealDamage {
            amount: Value::Constant(MUNITIONS_DAMAGE),
            target: chosen(FIRST_TARGET, any_target()),
        },
        needs_targets: true,
        target_optional: false,
        description: "When this token leaves the battlefield, it deals 2 damage to any target."
            .into(),
    };
    TokenDefinition {
        name: MUNITIONS.into(),
        card_types: vec![CardType::Artifact],
        subtypes: vec![],
        colors: vec![],
        power: None,
        toughness: None,
        keywords: BTreeMap::new(),
        abilities: Abilities {
            triggered: on_battlefield(vec![leaves]),
            ..Default::default()
        },
    }
}

/// Urza's Saga: a 0/0 colorless Construct artifact creature token with
/// "This token gets +1/+1 for each artifact you control."
pub(super) fn construct() -> TokenDefinition {
    let grows = StaticAbility::Continuous(StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Source,
        modification: Modification::ModifyPTPerCount {
            power: 1,
            toughness: 1,
            count: your_artifacts(),
        },
        condition: None,
    });
    TokenDefinition {
        name: CONSTRUCT.into(),
        card_types: vec![CardType::Artifact, CardType::Creature],
        subtypes: subtypes(&[CONSTRUCT]),
        colors: vec![],
        power: Some(0),
        toughness: Some(0),
        keywords: BTreeMap::new(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![grows]),
            ..Default::default()
        },
    }
}
