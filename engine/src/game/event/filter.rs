use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::{AttackTarget, GameState};
use crate::game::zone::ZoneType;

use super::bind_epoch::bind_event_epoch;
use super::matching::object_matches_filters;
use super::{DamageTarget, GameEvent, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::ability::TriggeredAbility;

/// CR 508.1: the count of a creature that attacked once this turn.
const FIRST_ATTACK: u32 = 1;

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

pub(super) fn event_triggers(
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
        (
            TriggerEvent::Chapter(chapter),
            GameEvent::LoreCountersAdded {
                object_id,
                before,
                after,
            },
        ) => *object_id == source_id && before < chapter && after >= chapter,
        (TriggerEvent::BecomesTarget, GameEvent::BecameTarget { object_id, .. }) => {
            *object_id == source_id
        }
        (TriggerEvent::Sacrifices, GameEvent::Sacrificed { controller, .. }) => {
            controller == source_controller
        }
        (
            TriggerEvent::CountersPutOnSource(wanted),
            GameEvent::CountersPut { object_id, counter },
        ) => *object_id == source_id && wanted == counter,
        (TriggerEvent::EntersTapped, GameEvent::EnteredTapped { .. }) => true,
        (TriggerEvent::BecomesTapped, GameEvent::BecameTapped { object_id, .. }) => {
            *object_id == source_id
        }
        (TriggerEvent::BecomesBlocked, GameEvent::BecameBlocked { attacker, .. }) => {
            *attacker == source_id
        }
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
        TriggerFilter::InterveningIf(condition) => {
            let mut condition = condition.clone();
            bind_event_epoch(state, event, &mut condition);
            state
                .condition_holds(&condition, source_controller)
                .unwrap_or(false)
        }
        TriggerFilter::SourceAttacks => matches!(
            event,
            GameEvent::Attacking { attackers, .. }
                if attackers.iter().any(|(attacker, _)| *attacker == source_id)
        ),
        TriggerFilter::OncePerStep => true,
        TriggerFilter::OncePerBatch => true,
        TriggerFilter::OncePerTurn => true,
        TriggerFilter::LeftBattlefieldAsNoncreature => {
            event_object_id(event).is_some_and(|object_id| {
                state
                    .turn_trackers
                    .left_battlefield_as_creature
                    .get(&object_id)
                    == Some(&false)
            })
        }
        TriggerFilter::OptionalCostPaid => state
            .entering_cast_record(source_id, entered_from_stack(event, source_id))
            .is_some_and(|record| record.was_kicked()),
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
        TriggerFilter::AnyOf(filters) => filters
            .iter()
            .any(|filter| check_filter(filter, event, source_id, source_controller, state)),
        TriggerFilter::AllOf(filters) => filters
            .iter()
            .all(|filter| check_filter(filter, event, source_id, source_controller, state)),
        TriggerFilter::NoManaSpent => {
            let GameEvent::SpellCast { object_id, .. } = event else {
                return false;
            };
            state
                .cast_record(*object_id)
                .is_some_and(|record| record.mana_spent == 0)
        }
        TriggerFilter::CastWithOptionalCost(index) => {
            let GameEvent::SpellCast { object_id, .. } = event else {
                return false;
            };
            state
                .cast_record(*object_id)
                .is_some_and(|record| record.optional_costs.contains(index))
        }
        TriggerFilter::OwnedBy(player_ref) => {
            let owner = match event {
                GameEvent::ZoneChange { owner, .. } => Some(owner.as_str()),
                _ => None,
            };
            player_ref_matches(player_ref, owner, source_controller)
        }
        TriggerFilter::SourceHasCounter(counter) => state
            .objects
            .get(&source_id)
            .is_some_and(|source| source.counter_count(counter) > 0),
        TriggerFilter::SourceFirstAttackThisTurn => {
            state.turn_trackers.attacks_declared.get(&source_id) == Some(&FIRST_ATTACK)
        }
        TriggerFilter::SpellNumberThisTurn(number) => {
            let GameEvent::SpellCast { controller, .. } = event else {
                return false;
            };
            state.spells_cast_this_turn(controller) == *number
        }
        TriggerFilter::SpellManaValueEqualsSourceCounters(counter) => {
            let GameEvent::SpellCast { object_id, .. } = event else {
                return false;
            };
            state
                .objects
                .get(&source_id)
                .is_some_and(|source| source.counter_count(counter) == state.mana_value(*object_id))
        }
        TriggerFilter::DrawnCardNumberThisTurn(number) => {
            let GameEvent::CardDrawn { player_id } = event else {
                return false;
            };
            state.turn_trackers.cards_drawn_this_turn_by(player_id) == *number
        }
        TriggerFilter::DrawExceptFirstInDrawStep => {
            let GameEvent::CardDrawn { player_id } = event else {
                return false;
            };
            let in_draw_step = state.phase == Phase::Beginning(BeginningStep::Draw)
                && state.active_player().id == *player_id;
            let first_in_draw_step =
                in_draw_step && state.turn_trackers.cards_drawn_this_step_by(player_id) <= 1;
            !first_in_draw_step
        }
        TriggerFilter::DamageTargetIsSelf => matches!(
            event,
            GameEvent::DamageDealt {
                target: DamageTarget::Object(object_id),
                ..
            } if *object_id == source_id
        ),
        TriggerFilter::DamageTargetIsOpponent => matches!(
            event,
            GameEvent::DamageDealt {
                target: DamageTarget::Player(player_id),
                ..
            } if player_id != source_controller
        ),
        TriggerFilter::DamageTargetIsPlayerOrPlaneswalker => match event {
            GameEvent::DamageDealt {
                target: DamageTarget::Player(_),
                ..
            } => true,
            GameEvent::DamageDealt {
                target: DamageTarget::Object(object_id),
                ..
            } => state.effective_card(*object_id).is_some_and(|card| {
                card.card_types
                    .contains(&crate::game::card::CardType::Planeswalker)
            }),
            _ => false,
        },
        TriggerFilter::FromZone(zone) => matches!(
            event,
            GameEvent::ZoneChange { from: Some(from), .. } if from == zone
        ),
        TriggerFilter::AttacksYouOrYourPlaneswalker => {
            source_attacks(event, source_id, source_controller, state)
        }
        TriggerFilter::AttacksPlayerOrTheirPlaneswalker(player_id) => {
            source_attacks(event, source_id, player_id, state)
        }
    }
}

/// Whether the source attacks `defender` or a planeswalker that `defender`
/// controls as the creature attacks (CR 603.2).
fn source_attacks(
    event: &GameEvent,
    source_id: ObjectId,
    defender: &str,
    state: &GameState,
) -> bool {
    let GameEvent::Attacking { attackers, .. } = event else {
        return false;
    };
    attackers.iter().any(|(attacker, target)| {
        *attacker == source_id
            && match target {
                AttackTarget::Player(player_id) => player_id == defender,
                AttackTarget::Planeswalker(object_id) => state
                    .objects
                    .get(object_id)
                    .is_some_and(|card| card.controller() == defender),
                AttackTarget::Battle(_) => false,
            }
    })
}

/// Writes `player_id` as the "you" of "attacks you or a planeswalker you
/// control" in an ability that an effect of that player gives to
/// permanents of other players.
pub(crate) fn name_attacked_player(ability: &mut TriggeredAbility, player_id: &str) {
    for filter in &mut ability.filters {
        name_attacked_player_in(filter, player_id);
    }
}

fn name_attacked_player_in(filter: &mut TriggerFilter, player_id: &str) {
    match filter {
        TriggerFilter::AttacksYouOrYourPlaneswalker => {
            *filter = TriggerFilter::AttacksPlayerOrTheirPlaneswalker(player_id.to_string());
        }
        TriggerFilter::Not(inner) => name_attacked_player_in(inner, player_id),
        TriggerFilter::AnyOf(filters) | TriggerFilter::AllOf(filters) => {
            for inner in filters {
                name_attacked_player_in(inner, player_id);
            }
        }
        _ => {}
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

fn entered_from_stack(event: &GameEvent, source_id: ObjectId) -> bool {
    matches!(
        event,
        GameEvent::ZoneChange {
            object_id,
            from: Some(ZoneType::Stack),
            to: ZoneType::Battlefield,
            ..
        } if *object_id == source_id
    )
}

pub(super) fn event_object_id(event: &GameEvent) -> Option<ObjectId> {
    match event {
        GameEvent::ZoneChange { object_id, .. } => Some(*object_id),
        GameEvent::DamageDealt { source_id, .. } => Some(*source_id),
        GameEvent::SpellCast { object_id, .. } => Some(*object_id),
        GameEvent::LoreCountersAdded { object_id, .. } => Some(*object_id),
        // The spell or ability that targets, which a ward trigger counters.
        GameEvent::BecameTarget { entry_id, .. } => Some(*entry_id),
        GameEvent::Sacrificed { object_id, .. } => Some(*object_id),
        GameEvent::CountersPut { object_id, .. } => Some(*object_id),
        GameEvent::EnteredTapped { object_id, .. } => Some(*object_id),
        GameEvent::BecameTapped { object_id, .. } => Some(*object_id),
        GameEvent::BecameBlocked { blocker, .. } => Some(*blocker),
        _ => None,
    }
}

fn event_controller(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::ZoneChange { controller, .. }
        | GameEvent::SpellCast { controller, .. }
        | GameEvent::BecameTarget { controller, .. }
        | GameEvent::Sacrificed { controller, .. }
        | GameEvent::EnteredTapped { controller, .. }
        | GameEvent::BecameTapped { controller, .. }
        | GameEvent::BecameBlocked { controller, .. } => Some(controller),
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
pub(super) fn event_subject(event: &GameEvent) -> Option<&str> {
    match event {
        GameEvent::DamageDealt {
            target: DamageTarget::Player(player_id),
            ..
        } => Some(player_id),
        other => event_player(other),
    }
}

#[cfg(test)]
mod tests_sacrifices;

#[cfg(test)]
#[path = "tests_review9_attacks_you.rs"]
mod tests_review9_attacks_you;
