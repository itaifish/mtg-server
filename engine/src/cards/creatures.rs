use std::collections::{BTreeMap, HashMap};

use super::builders::on_battlefield;
use crate::game::ability::{
    Abilities, AbilityCost, AbilityEffect, ActivatedAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::{
    target_requirements, ControllerFilter, Effect, Filter, PlayerSpec, TargetKind, TargetSpec,
    TokenDefinition, TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaProduction, ManaType};
use crate::game::zone::ZoneType;

mod boros;
mod eldrazi;

use boros::{
    captain_james_t_kirk, guide_of_souls, ocelot_pride, ragavan_nimble_pilferer, voice_of_victory,
};
use eldrazi::{
    devourer_of_destiny, glaring_fleshraker, obsidian_charmaw, thought_knot_seer,
    ulamog_the_ceaseless_hunger,
};

const ONE: Value = Value::Constant(1);

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        guide_of_souls(),
        voice_of_victory(),
        ragavan_nimble_pilferer(),
        captain_james_t_kirk(),
        ocelot_pride(),
        glaring_fleshraker(),
        thought_knot_seer(),
        devourer_of_destiny(),
        ulamog_the_ceaseless_hunger(),
        obsidian_charmaw(),
    ]
}

fn triggered(
    trigger: TriggerEvent,
    filters: Vec<TriggerFilter>,
    effect: Effect,
    description: &str,
) -> TriggeredAbility {
    TriggeredAbility {
        trigger,
        filters,
        needs_targets: !target_requirements(&effect).is_empty(),
        target_optional: false,
        effect,
        description: description.into(),
    }
}

fn enters_battlefield() -> TriggerEvent {
    TriggerEvent::EntersZone {
        zone: ZoneType::Battlefield,
    }
}

/// CR 508.1m: "whenever this creature attacks".
fn this_attacks(effect: Effect, description: &str) -> TriggeredAbility {
    triggered(
        TriggerEvent::Attacks,
        vec![TriggerFilter::SourceAttacks],
        effect,
        description,
    )
}

/// CR 603.6a: "when this creature enters".
fn this_enters(effect: Effect, description: &str) -> TriggeredAbility {
    triggered(
        enters_battlefield(),
        vec![TriggerFilter::IsSelf],
        effect,
        description,
    )
}

/// CR 113.6k: "when you cast this spell" functions on the stack.
fn when_cast(effect: Effect, description: &str) -> HashMap<ZoneType, Vec<TriggeredAbility>> {
    HashMap::from([(
        ZoneType::Stack,
        vec![triggered(
            TriggerEvent::SpellCast,
            vec![TriggerFilter::IsSelf],
            effect,
            description,
        )],
    )])
}

fn keywords(printed: &[Keyword]) -> BTreeMap<Keyword, u32> {
    printed
        .iter()
        .cloned()
        .map(|keyword| (keyword, 1))
        .collect()
}

fn chosen(index: usize, kind: TargetKind) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: vec![kind],
    }
}

fn restricted(kind: TargetKind, controller: ControllerFilter, filters: Vec<Filter>) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(kind),
        controller,
        filters,
    })
}

pub(super) fn filter(extended: ExtendedFilter) -> Filter {
    Filter::Extended(extended)
}

pub(super) fn not(extended: ExtendedFilter) -> Filter {
    filter(ExtendedFilter::Not(Box::new(filter(extended))))
}

/// CR 105.2c: a colorless object has no color.
pub(super) fn colorless() -> Filter {
    not(ExtendedFilter::Colored)
}

/// "Target permanent that's one or more colors."
fn colored_permanent() -> TargetKind {
    restricted(
        TargetKind::Permanent,
        ControllerFilter::Any,
        vec![filter(ExtendedFilter::Colored)],
    )
}

/// "Target opponent", for the nodes that name the target as a player.
fn target_opponent(index: usize) -> Effect {
    ExtendedEffect::DeclareTarget {
        index,
        kinds: vec![TargetKind::Extended(ExtendedTargetKind::Opponent)],
    }
    .into()
}

fn creature_token(name: &str, color: Option<Color>, power: i32, toughness: i32) -> TokenDefinition {
    TokenDefinition {
        name: name.into(),
        card_types: vec![CardType::Creature],
        subtypes: name.split(' ').map(String::from).collect(),
        colors: color.into_iter().collect(),
        power: Some(power),
        toughness: Some(toughness),
        keywords: BTreeMap::new(),
        abilities: Abilities::default(),
    }
}

fn create_token(token: TokenDefinition, count: Value, player: PlayerSpec) -> Effect {
    Effect::CreateToken {
        token: TokenSource::Defined(Box::new(token)),
        count,
        player,
    }
}

/// A 0/1 colorless Eldrazi Spawn creature token with "Sacrifice this
/// token: Add {C}."
pub(super) fn eldrazi_spawn() -> TokenDefinition {
    let sacrifice_for_mana = ActivatedAbility {
        costs: vec![AbilityCost::SacrificeSelf],
        effect: AbilityEffect::AddMana(vec![ManaProduction::new(ManaType::Colorless, 1)]),
        is_mana_ability: true,
        activate_only_as_sorcery: false,
        target_optional: false,
        condition: None,
        special_action: false,
    };
    TokenDefinition {
        abilities: Abilities {
            activated: on_battlefield(vec![sacrifice_for_mana]),
            ..Default::default()
        },
        ..creature_token("Eldrazi Spawn", None, 0, 1)
    }
}
