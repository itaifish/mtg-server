use serde::{Deserialize, Serialize};

use super::ability::{AbilityCost, TriggeredAbility};
use super::card::{ObjectId, PlayerId};
use super::counter::CounterType;
use super::effect::extended::bind_event_subjects;
use super::effect::{Condition, Effect, Filter, Value};
use super::mana::ManaType;
use super::phases_and_steps::{BeginningStep, Phase};
use super::stack::StackEntryKind;
use super::state::{AttackTarget, GameState};
use super::zone::ZoneType;

mod matching;
mod query;

#[cfg(test)]
pub use matching::card_matches_filters;
pub use matching::object_matches_filters;
pub use matching::object_matches_filters_from;
#[cfg(test)]
pub use query::FILTERED_PLAYERS;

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
    /// CR 603.4: the ability triggers only if the condition is true, and
    /// does nothing if it is false as the ability resolves.
    InterveningIf(Condition),
    /// CR 508.1m: "whenever this creature attacks".
    SourceAttacks,
    /// "Whenever one or more": the ability triggers once for the events of
    /// one step, such as one deal of combat damage (CR 510.2).
    OncePerStep,
    /// CR 603.2: the ability triggers once for all matching events of the
    /// current action, such as several creatures dying at once.
    OncePerBatch,
    /// The source was revealed from its owner's opening hand.
    SourceRevealedFromOpeningHand,
    /// The active player's first upkeep is starting.
    FirstUpkeep,
    /// The spell that was cast has a mana value equal to the number of
    /// these counters on the source.
    SpellManaValueEqualsSourceCounters(CounterType),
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
    #[serde(default)]
    pub target_optional: bool,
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
    /// CR 614.1c: "enters with X counters", where the count is read as the
    /// permanent enters. `Value::XValue` is the X the spell was cast with.
    EntersWithValue {
        counter: CounterType,
        count: Value,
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

#[derive(Debug, Default)]
pub struct CollectedTriggers {
    pub triggers: Vec<PendingTrigger>,
    /// CR 603.7b: the delayed triggered abilities that triggered.
    pub delayed: Vec<u64>,
    /// The `OncePerStep` abilities that triggered, by source and index.
    pub once_per_step: Vec<(ObjectId, usize)>,
    /// The `OncePerBatch` abilities that triggered, by source and index.
    pub batch: Vec<(ObjectId, usize)>,
}

/// CR 603.2: every ability that triggers on `event`.
/// - CR 113.6: an ability of a permanent functions on the battlefield, and
///   is read after continuous effects (CR 613).
/// - CR 603.10a: a leaves-the-battlefield ability looks back in time, so
///   the object that left triggers from what is printed on it.
/// - CR 113.6k: "when you cast this spell" functions on the stack.
/// - CR 603.7: delayed triggered abilities trigger once.
pub fn collect_triggers(state: &GameState, event: &GameEvent) -> CollectedTriggers {
    let mut collected = CollectedTriggers::default();
    if creature_entry_is_silent(state, event) {
        return collected;
    }

    let mut sources: Vec<(ObjectId, PlayerId, Vec<TriggeredAbility>)> = vec![];
    for source_id in &state.battlefield {
        let Some(card) = state.objects.get(source_id) else {
            continue;
        };
        if card
            .definition
            .abilities
            .triggered_in(ZoneType::Battlefield)
            .is_empty()
        {
            continue;
        }
        let Some(effective) = state.effective_card(*source_id) else {
            continue;
        };
        sources.push((
            *source_id,
            card.controller().clone(),
            effective
                .abilities
                .triggered_in(ZoneType::Battlefield)
                .to_vec(),
        ));
    }
    if let GameEvent::ZoneChange {
        object_id,
        from: Some(ZoneType::Battlefield),
        controller,
        ..
    } = event
    {
        if !state.battlefield.contains(object_id) {
            if let Some(card) = state.objects.get(object_id) {
                sources.push((
                    *object_id,
                    controller.clone(),
                    card.definition
                        .abilities
                        .triggered_in(ZoneType::Battlefield)
                        .to_vec(),
                ));
            }
        }
    }
    for (player_id, zones) in &state.player_zones {
        for source_id in &zones.hand {
            if let Some(card) = state.objects.get(source_id) {
                let abilities = card.definition.abilities.triggered_in(ZoneType::Hand);
                if !abilities.is_empty() {
                    sources.push((*source_id, player_id.clone(), abilities.to_vec()));
                }
            }
        }
        for source_id in &zones.graveyard {
            if let Some(card) = state.objects.get(source_id) {
                sources.push((
                    *source_id,
                    player_id.clone(),
                    card.definition
                        .abilities
                        .triggered_in(ZoneType::Graveyard)
                        .to_vec(),
                ));
            }
        }
    }
    for entry in state.stack.entries() {
        let StackEntryKind::Spell { object_id } = &entry.kind else {
            continue;
        };
        if let Some(card) = state.objects.get(object_id) {
            sources.push((
                *object_id,
                entry.controller.clone(),
                card.definition
                    .abilities
                    .triggered_in(ZoneType::Stack)
                    .to_vec(),
            ));
        }
    }

    for (source_id, controller, abilities) in sources {
        for (index, ability) in abilities.iter().enumerate() {
            if !trigger_matches(ability, event, source_id, &controller, state) {
                continue;
            }
            if ability.filters.contains(&TriggerFilter::OncePerStep) {
                let already = state.continuous_effects.triggered_this_step(
                    state.turn_number,
                    state.phase,
                    source_id,
                    index,
                ) || collected.once_per_step.contains(&(source_id, index));
                if already {
                    continue;
                }
                collected.once_per_step.push((source_id, index));
            }
            if ability.filters.contains(&TriggerFilter::OncePerBatch) {
                let already = state
                    .batch_triggers
                    .get(&(source_id, index))
                    .is_some_and(|action| *action == state.action_count)
                    || collected.batch.contains(&(source_id, index));
                if already {
                    continue;
                }
                collected.batch.push((source_id, index));
            }
            collected.triggers.push(PendingTrigger {
                needs_targets: ability.needs_targets,
                target_optional: ability.target_optional,
                ..pending_trigger(
                    source_id,
                    &controller,
                    &ability.effect,
                    &ability.filters,
                    &ability.description,
                    event,
                )
            });
        }
    }

    for delayed in state.continuous_effects.delayed_triggers() {
        let matches = event_triggers(
            &delayed.trigger,
            &delayed.filters,
            event,
            delayed.source_id,
            &delayed.controller,
            state,
        );
        if matches {
            collected.delayed.push(delayed.id);
            collected.triggers.push(pending_trigger(
                delayed.source_id,
                &delayed.controller,
                &delayed.effect,
                &delayed.filters,
                &delayed.description,
                event,
            ));
        }
    }
    collected
}

/// "Creatures entering don't cause abilities to trigger."
fn creature_entry_is_silent(state: &GameState, event: &GameEvent) -> bool {
    let GameEvent::ZoneChange {
        object_id,
        to: ZoneType::Battlefield,
        ..
    } = event
    else {
        return false;
    };
    state
        .effective_card(*object_id)
        .is_some_and(|card| card.is_creature())
        && state.creature_entries_dont_trigger()
}

/// CR 603.4: an ability with an intervening "if" checks its condition
/// again as it resolves.
fn pending_trigger(
    source_id: ObjectId,
    controller: &str,
    effect: &Effect,
    filters: &[TriggerFilter],
    description: &str,
    event: &GameEvent,
) -> PendingTrigger {
    let mut effect = effect.clone();
    bind_event_subjects(&mut effect, event_object_id(event), event_subject(event));
    for filter in filters {
        if let TriggerFilter::InterveningIf(condition) = filter {
            effect = Effect::Conditional {
                condition: condition.clone(),
                then_effect: Box::new(effect),
                else_effect: None,
            };
        }
    }
    PendingTrigger {
        source_id,
        controller: controller.to_string(),
        effect,
        needs_targets: false,
        target_optional: false,
        description: description.to_string(),
    }
}

pub fn trigger_matches(
    trigger: &TriggeredAbility,
    event: &GameEvent,
    source_id: ObjectId,
    source_controller: &str,
    state: &GameState,
) -> bool {
    event_triggers(
        &trigger.trigger,
        &trigger.filters,
        event,
        source_id,
        source_controller,
        state,
    )
}

fn event_triggers(
    trigger: &TriggerEvent,
    filters: &[TriggerFilter],
    event: &GameEvent,
    source_id: ObjectId,
    source_controller: &str,
    state: &GameState,
) -> bool {
    let event_matches = match (trigger, event) {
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
        && filters
            .iter()
            .all(|filter| check_filter(filter, event, source_id, source_controller, state))
}

pub(crate) fn check_filter(
    filter: &TriggerFilter,
    event: &GameEvent,
    source_id: ObjectId,
    source_controller: &str,
    state: &GameState,
) -> bool {
    match filter {
        TriggerFilter::IsSelf => event_object_id(event) == Some(source_id),
        TriggerFilter::ControlledBy(player_ref) => {
            let controller =
                event_controller(event).or_else(|| damage_source_controller(event, state));
            player_ref_matches(player_ref, controller, source_controller)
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
        TriggerFilter::ObjectMatches(filters) => event_object_id(event)
            .is_some_and(|object_id| object_matches_filters(state, object_id, filters)),
        TriggerFilter::Not(inner) => {
            !check_filter(inner, event, source_id, source_controller, state)
        }
        TriggerFilter::InterveningIf(condition) => state
            .condition_holds(condition, source_controller)
            .unwrap_or(false),
        TriggerFilter::SourceAttacks => matches!(
            event,
            GameEvent::Attacking { attackers, .. }
                if attackers.iter().any(|(attacker, _)| *attacker == source_id)
        ),
        TriggerFilter::OncePerStep => true,
        TriggerFilter::OncePerBatch => true,
        TriggerFilter::SourceRevealedFromOpeningHand => {
            state.opening_hand_revealed.contains(&source_id)
        }
        TriggerFilter::FirstUpkeep => match event {
            GameEvent::PhaseStarted {
                phase,
                active_player,
            } => {
                *phase == Phase::Beginning(BeginningStep::Upkeep)
                    && !state.first_upkeeps_started.contains(active_player)
            }
            _ => false,
        },
        TriggerFilter::SpellManaValueEqualsSourceCounters(counter) => {
            let GameEvent::SpellCast { object_id, .. } = event else {
                return false;
            };
            state
                .objects
                .get(&source_id)
                .is_some_and(|source| source.counter_count(counter) == state.mana_value(*object_id))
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

/// "Whenever a creature you control deals damage": the controller of the
/// source of the damage.
fn damage_source_controller<'a>(event: &GameEvent, state: &'a GameState) -> Option<&'a str> {
    let GameEvent::DamageDealt { source_id, .. } = event else {
        return None;
    };
    state
        .objects
        .get(source_id)
        .map(|source| source.controller().as_str())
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

/// The player that the effect of a triggered ability calls "that player":
/// the player who was dealt damage, or the player of the event.
fn event_subject(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::DamageDealt {
            target: DamageTarget::Player(player_id),
            ..
        } => Some(player_id),
        other => event_player(other),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_collect;
#[cfg(test)]
mod tests_filters;
#[cfg(test)]
mod tests_zone_change;
