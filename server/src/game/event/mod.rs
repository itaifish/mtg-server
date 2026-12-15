use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ability::{AbilityCost, TriggeredAbility};
use super::card::{CardDefinition, CardInstance, ObjectId, PlayerId};
use super::counter::CounterType;
use super::effect::{Condition, Effect, Filter};
use super::mana::ManaType;
use super::phases_and_steps::Phase;
use super::state::AttackTarget;
use super::zone::ZoneType;

/// Something that happened in the game and that abilities can trigger on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GameEvent {
    ZoneChange {
        object_id: ObjectId,
        /// `None` for an object that was in no zone, such as a token that is
        /// being created.
        from: Option<ZoneType>,
        to: ZoneType,
        owner: PlayerId,
        controller: PlayerId,
    },
    DamageDealt {
        source_id: ObjectId,
        target: DamageTarget,
        amount: u32,
        is_combat: bool,
    },
    LifeGained {
        player_id: PlayerId,
        amount: u32,
    },
    LifeLost {
        player_id: PlayerId,
        amount: u32,
    },
    CardDrawn {
        player_id: PlayerId,
    },
    ManaAdded {
        player_id: PlayerId,
        mana_type: ManaType,
        amount: u32,
    },
    SpellCast {
        object_id: ObjectId,
        controller: PlayerId,
    },
    PhaseStarted {
        phase: Phase,
        active_player: PlayerId,
    },
    /// CR 508.1: one or more creatures are declared as attackers.
    Attacking {
        player_id: PlayerId,
        attackers: Vec<(ObjectId, AttackTarget)>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DamageTarget {
    Player(PlayerId),
    Object(ObjectId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerEvent {
    EntersZone {
        zone: ZoneType,
    },
    LeavesZone {
        zone: ZoneType,
    },
    /// CR 700.4: "dies" is a transition from the battlefield to a graveyard.
    ZoneTransition {
        from: ZoneType,
        to: ZoneType,
    },
    DamageDealt,
    LifeGained,
    LifeLost,
    CardDrawn,
    ManaAdded,
    SpellCast,
    PhaseStarted {
        phase: Phase,
    },
    /// CR 508.1m: "whenever you attack".
    Attacks,
}

/// Narrows which events match a trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerFilter {
    ObjectMatches(Vec<Filter>),
    ControlledBy(TriggerPlayerRef),
    /// The object of the event is the source of the ability ("when this
    /// enters").
    IsSelf,
    PlayerIs(TriggerPlayerRef),
    IsCombatDamage,
    DamageTargetIsPlayer,
    Not(Box<TriggerFilter>),
}

/// A player, relative to the controller of the ability's source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerPlayerRef {
    You,
    Opponent,
    Any,
}

/// CR 603.3: an ability that triggered and waits to go on the stack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingTrigger {
    pub source_id: ObjectId,
    pub controller: PlayerId,
    pub effect: Effect,
    pub needs_targets: bool,
    pub description: String,
}

/// CR 614.1a: how a replacement effect changes an event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EventModification {
    Prevent,
    /// CR 614.1d
    EntersTapped,
    /// CR 614.1c
    EntersWith {
        counter: CounterType,
        count: u32,
    },
    EntersTappedUnless(Condition),
    /// CR 614.12a: the affected player may pay `cost` before the permanent
    /// enters. If the player does not pay, `fallback` applies.
    ChooseOrElse {
        cost: Vec<AbilityCost>,
        fallback: Box<EventModification>,
    },
    RedirectToZone(ZoneType),
    ReplaceWith(Effect),
}

pub fn trigger_matches(
    trigger: &TriggeredAbility,
    event: &GameEvent,
    source_id: ObjectId,
    source_controller: &str,
    objects: &BTreeMap<ObjectId, CardInstance>,
) -> bool {
    let event_matches = match (&trigger.trigger, event) {
        (TriggerEvent::EntersZone { zone }, GameEvent::ZoneChange { to, .. }) => zone == to,
        (TriggerEvent::LeavesZone { zone }, GameEvent::ZoneChange { from, .. }) => {
            Some(zone) == from.as_ref()
        }
        (
            TriggerEvent::ZoneTransition { from: tf, to: tt },
            GameEvent::ZoneChange { from, to, .. },
        ) => Some(tf) == from.as_ref() && tt == to,
        (TriggerEvent::DamageDealt, GameEvent::DamageDealt { .. }) => true,
        (TriggerEvent::LifeGained, GameEvent::LifeGained { .. }) => true,
        (TriggerEvent::LifeLost, GameEvent::LifeLost { .. }) => true,
        (TriggerEvent::CardDrawn, GameEvent::CardDrawn { .. }) => true,
        (TriggerEvent::ManaAdded, GameEvent::ManaAdded { .. }) => true,
        (TriggerEvent::SpellCast, GameEvent::SpellCast { .. }) => true,
        (TriggerEvent::PhaseStarted { phase: tp }, GameEvent::PhaseStarted { phase: ep, .. }) => {
            tp == ep
        }
        (TriggerEvent::Attacks, GameEvent::Attacking { .. }) => true,
        _ => false,
    };

    event_matches
        && trigger
            .filters
            .iter()
            .all(|filter| check_filter(filter, event, source_id, source_controller, objects))
}

fn check_filter(
    filter: &TriggerFilter,
    event: &GameEvent,
    source_id: ObjectId,
    source_controller: &str,
    objects: &BTreeMap<ObjectId, CardInstance>,
) -> bool {
    match filter {
        TriggerFilter::IsSelf => event_object_id(event) == Some(source_id),
        TriggerFilter::ControlledBy(player_ref) => {
            player_ref_matches(player_ref, event_controller(event), source_controller)
        }
        TriggerFilter::PlayerIs(player_ref) => {
            player_ref_matches(player_ref, event_player(event), source_controller)
        }
        TriggerFilter::IsCombatDamage => {
            matches!(
                event,
                GameEvent::DamageDealt {
                    is_combat: true,
                    ..
                }
            )
        }
        TriggerFilter::DamageTargetIsPlayer => {
            matches!(
                event,
                GameEvent::DamageDealt {
                    target: DamageTarget::Player(_),
                    ..
                }
            )
        }
        TriggerFilter::ObjectMatches(filters) => {
            let obj_id = match event_object_id(event) {
                Some(id) => id,
                None => return false,
            };
            match objects.get(&obj_id) {
                Some(card) => card_matches_filters(&card.definition, filters),
                None => false,
            }
        }
        TriggerFilter::Not(inner) => {
            !check_filter(inner, event, source_id, source_controller, objects)
        }
    }
}

fn player_ref_matches(
    player_ref: &TriggerPlayerRef,
    player: Option<&str>,
    source_controller: &str,
) -> bool {
    match player_ref {
        TriggerPlayerRef::You => player == Some(source_controller),
        TriggerPlayerRef::Opponent => player.is_some_and(|id| id != source_controller),
        TriggerPlayerRef::Any => true,
    }
}

fn event_object_id(event: &GameEvent) -> Option<ObjectId> {
    match event {
        GameEvent::ZoneChange { object_id, .. } => Some(*object_id),
        GameEvent::DamageDealt { source_id, .. } => Some(*source_id),
        GameEvent::SpellCast { object_id, .. } => Some(*object_id),
        _ => None,
    }
}

fn event_controller(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::ZoneChange { controller, .. } | GameEvent::SpellCast { controller, .. } => {
            Some(controller)
        }
        _ => None,
    }
}

fn event_player(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::LifeGained { player_id, .. }
        | GameEvent::LifeLost { player_id, .. }
        | GameEvent::CardDrawn { player_id }
        | GameEvent::ManaAdded { player_id, .. }
        | GameEvent::Attacking { player_id, .. } => Some(player_id),
        GameEvent::PhaseStarted { active_player, .. } => Some(active_player),
        _ => None,
    }
}

pub fn card_matches_filters(def: &CardDefinition, filters: &[Filter]) -> bool {
    filters.iter().all(|f| match f {
        Filter::HasType(t) => def.card_types.iter().any(|ct| format!("{:?}", ct) == *t),
        Filter::HasSubtype(s) => def.subtypes.contains(s),
        Filter::HasColor(c) => def.colors.contains(c),
        Filter::PowerLessOrEqual(n) => def.power.map(|p| p <= *n).unwrap_or(false),
        Filter::PowerGreaterOrEqual(n) => def.power.map(|p| p >= *n).unwrap_or(false),
        Filter::ToughnessLessOrEqual(n) => def.toughness.map(|t| t <= *n).unwrap_or(false),
        Filter::ManaValueLessOrEqual(n) => def
            .mana_cost
            .as_ref()
            .map(|c| c.mana_value() <= *n)
            .unwrap_or(false),
    })
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_zone_change;
