use std::collections::BTreeMap;

use super::super::builders::{card_type, cost, enters, on_battlefield, subtypes, G, M4};
use super::texts::*;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::continuous::{AffectedSelector, Layer, Modification, StaticContinuous};
use crate::game::effect::ramp::{LandDropFollowUp, RampEffect};
use crate::game::effect::{ControllerFilter, Effect, LibraryFilter, Selector};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol};
use crate::game::zone::ZoneType;

const GRAZER_POWER: i32 = 0;
const GRAZER_TOUGHNESS: i32 = 3;
const TITAN_SIZE: i32 = 6;
const SCOUT_SIZE: i32 = 1;
/// CR 208.2a: a "*" power or toughness is 0 outside the battlefield.
const STAR: i32 = 0;
const TITAN_LANDS: u32 = 2;
const GRAZER_TRIGGER: &str =
    "When this creature enters, you may put a land card from your hand onto the battlefield tapped.";
const TITAN_TRIGGER: &str = "Whenever this creature enters or attacks, you may search your library for up to two land cards, put them onto the battlefield tapped, then shuffle.";
const COLOSSUS_TRIGGER: &str = "When this creature enters, you may put a land card from your hand onto the battlefield tapped. If you do, draw a card and repeat this process.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        arboreal_grazer(),
        primeval_titan(),
        cultivator_colossus(),
        sakura_tribe_scout(),
    ]
}

fn keywords(printed: &[Keyword]) -> BTreeMap<Keyword, u32> {
    printed.iter().map(|keyword| (keyword.clone(), 1)).collect()
}

struct Body<'a> {
    name: &'a str,
    oracle_id: &'a str,
    rules_text: &'a str,
    mana_cost: &'a [ManaSymbol],
    power: i32,
    toughness: i32,
    creature_types: &'a [&'a str],
}

fn creature(body: Body, abilities: Abilities, printed: &[Keyword]) -> CardDefinition {
    CardDefinition {
        name: body.name.into(),
        oracle_id: body.oracle_id.into(),
        mana_cost: Some(cost(body.mana_cost)),
        colors: vec![Color::Green],
        card_types: vec![CardType::Creature],
        subtypes: subtypes(body.creature_types),
        power: Some(body.power),
        toughness: Some(body.toughness),
        rules_text: body.rules_text.into(),
        abilities,
        keywords: keywords(printed),
        ..Default::default()
    }
}

fn land_from_hand(tapped: bool, follow_up: LandDropFollowUp) -> Effect {
    RampEffect::PutLandFromHand { tapped, follow_up }.into()
}

fn arboreal_grazer() -> CardDefinition {
    creature(
        Body {
            name: "Arboreal Grazer",
            oracle_id: ARBOREAL_GRAZER_ID,
            rules_text: ARBOREAL_GRAZER_TEXT,
            mana_cost: &[G],
            power: GRAZER_POWER,
            toughness: GRAZER_TOUGHNESS,
            creature_types: &["Sloth", "Beast"],
        },
        Abilities {
            triggered: on_battlefield(vec![enters(
                land_from_hand(true, LandDropFollowUp::Nothing),
                GRAZER_TRIGGER,
            )]),
            ..Default::default()
        },
        &[Keyword::Reach],
    )
}

fn primeval_titan() -> CardDefinition {
    let search = || Effect::SearchLibrary {
        filter: LibraryFilter {
            card_types: vec![CardType::Land],
            ..Default::default()
        },
        destination: ZoneType::Battlefield,
        count: TITAN_LANDS,
        reveal: false,
        tapped: true,
        shuffle: true,
    };
    let attacks = TriggeredAbility {
        trigger: TriggerEvent::Attacks,
        filters: vec![TriggerFilter::SourceAttacks],
        effect: search(),
        needs_targets: false,
        target_optional: false,
        description: TITAN_TRIGGER.into(),
    };
    creature(
        Body {
            name: "Primeval Titan",
            oracle_id: PRIMEVAL_TITAN_ID,
            rules_text: PRIMEVAL_TITAN_TEXT,
            mana_cost: &[M4, G, G],
            power: TITAN_SIZE,
            toughness: TITAN_SIZE,
            creature_types: &["Giant"],
        },
        Abilities {
            triggered: on_battlefield(vec![enters(search(), TITAN_TRIGGER), attacks]),
            ..Default::default()
        },
        &[Keyword::Trample],
    )
}

/// CR 604.3, 613.4a: its power and toughness are defined in layer 7a.
fn cultivator_colossus() -> CardDefinition {
    let lands_you_control: StaticAbility = StaticContinuous {
        layer: Layer::PowerToughnessA,
        affected: AffectedSelector::Source,
        modification: Modification::SetPTToCount(Selector::Permanents {
            controller: ControllerFilter::You,
            filters: vec![card_type(CardType::Land)],
        }),
        condition: None,
    }
    .into();
    creature(
        Body {
            name: "Cultivator Colossus",
            oracle_id: CULTIVATOR_COLOSSUS_ID,
            rules_text: CULTIVATOR_COLOSSUS_TEXT,
            mana_cost: &[M4, G, G, G],
            power: STAR,
            toughness: STAR,
            creature_types: &["Plant", "Beast"],
        },
        Abilities {
            triggered: on_battlefield(vec![enters(
                land_from_hand(true, LandDropFollowUp::DrawAndRepeat),
                COLOSSUS_TRIGGER,
            )]),
            static_abilities: on_battlefield(vec![lands_you_control]),
            ..Default::default()
        },
        &[Keyword::Trample],
    )
}

fn sakura_tribe_scout() -> CardDefinition {
    let put_land = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf],
        land_from_hand(false, LandDropFollowUp::Nothing),
    );
    creature(
        Body {
            name: "Sakura-Tribe Scout",
            oracle_id: SAKURA_TRIBE_SCOUT_ID,
            rules_text: SAKURA_TRIBE_SCOUT_TEXT,
            mana_cost: &[G],
            power: SCOUT_SIZE,
            toughness: SCOUT_SIZE,
            creature_types: &["Snake", "Shaman", "Scout"],
        },
        Abilities {
            activated: on_battlefield(vec![put_land]),
            ..Default::default()
        },
        &[],
    )
}
