use crate::game::ability::{keyword_triggers, TriggeredAbility};
use crate::game::card::{ObjectId, PlayerId};
use crate::game::continuous::while_frozen;
use crate::game::effect::burn::bind_burn_event;
use crate::game::effect::extended::bind_event_subjects;
use crate::game::effect::valakut::bind_damage_amount;
use crate::game::effect::Effect;
use crate::game::stack::StackEntryKind;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::bind_epoch::{bind_event_epoch_in_effect, bind_source_epoch, bind_untap_epoch};
use super::filter::{event_object_id, event_subject, event_triggers, trigger_matches};
use super::spent_mana::bind_spent_mana;
use super::{GameEvent, PendingTrigger, TriggerFilter};

#[derive(Debug, Default)]
pub struct CollectedTriggers {
    pub triggers: Vec<PendingTrigger>,
    /// CR 603.7b: the delayed triggered abilities that triggered.
    pub delayed: Vec<u64>,
    /// The `OncePerStep` abilities that triggered, by source and index.
    pub once_per_step: Vec<(ObjectId, usize)>,
    /// The `OncePerBatch` abilities that triggered, by source and index.
    pub batch: Vec<(ObjectId, usize)>,
    pub once_per_turn: Vec<(ObjectId, usize)>,
}

/// An object whose triggered abilities may trigger, with the player who
/// controls them.
type TriggerSource = (ObjectId, PlayerId, Vec<TriggeredAbility>);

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

    let mut sources = battlefield_sources(state);
    sources.extend(left_battlefield_source(state, event));
    sources.extend(keyword_sources(state, event));
    sources.extend(hand_and_graveyard_sources(state));
    sources.extend(exile_sources(state));
    sources.extend(stack_sources(state));
    sources.extend(state.ring_triggers());

    for (source_id, controller, abilities) in sources {
        for (index, ability) in abilities.iter().enumerate() {
            if !trigger_matches(ability, event, source_id, &controller, state) {
                continue;
            }
            let Some(effect) = bind_spent_mana(state, source_id, event, &ability.effect) else {
                continue;
            };
            if claim_limited_trigger(state, &mut collected, ability, source_id, index) {
                let mut trigger = PendingTrigger {
                    needs_targets: ability.needs_targets,
                    target_optional: ability.target_optional,
                    ..pending_trigger(
                        source_id,
                        &controller,
                        &effect,
                        &ability.filters,
                        &ability.description,
                        event,
                    )
                };
                bind_untap_epoch(state, &mut trigger.effect);
                bind_source_epoch(state, source_id, &mut trigger.effect);
                bind_event_epoch_in_effect(state, event, &mut trigger.effect);
                collected.triggers.push(trigger);
            }
        }
    }

    collect_delayed_triggers(state, event, &mut collected);
    collected
}

fn battlefield_sources(state: &GameState) -> Vec<TriggerSource> {
    while_frozen(state, || gather_battlefield_sources(state))
}

fn gather_battlefield_sources(state: &GameState) -> Vec<TriggerSource> {
    let mut sources = vec![];
    // CR 613.1f: an effect can give a triggered ability to a permanent
    // that has none printed.
    let any_granted = state.grants_triggered_ability();
    for source_id in &state.battlefield {
        let Some(card) = state.objects.get(source_id) else {
            continue;
        };
        if !any_granted
            && card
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
    sources
}

/// The abilities that the keywords of permanents stand for.
/// - CR 702.21a: a permanent with ward that becomes a target triggers.
///   Only the target can trigger it.
/// - CR 702.108a: each permanent with prowess triggers on a spell cast.
fn keyword_sources(state: &GameState, event: &GameEvent) -> Vec<TriggerSource> {
    let candidates: Vec<ObjectId> = match event {
        GameEvent::BecameTarget { object_id, .. } => vec![*object_id],
        // CR 603.10a: undying looks back to the permanent that died.
        GameEvent::ZoneChange {
            object_id,
            from: Some(ZoneType::Battlefield),
            to: ZoneType::Graveyard,
            ..
        } => vec![*object_id],
        GameEvent::SpellCast { .. } => state.battlefield.iter().copied().collect(),
        _ => vec![],
    };
    candidates
        .into_iter()
        .filter_map(|object_id| {
            let card = state.objects.get(&object_id)?;
            let abilities = keyword_triggers(&state.effective_card(object_id)?.keywords);
            (!abilities.is_empty()).then(|| (object_id, card.controller().clone(), abilities))
        })
        .collect()
}

fn left_battlefield_source(state: &GameState, event: &GameEvent) -> Option<TriggerSource> {
    let GameEvent::ZoneChange {
        object_id,
        from: Some(ZoneType::Battlefield),
        controller,
        ..
    } = event
    else {
        return None;
    };
    if state.battlefield.contains(object_id) {
        return None;
    }
    let card = state.objects.get(object_id)?;
    Some((
        *object_id,
        controller.clone(),
        card.definition
            .abilities
            .triggered_in(ZoneType::Battlefield)
            .to_vec(),
    ))
}

fn hand_and_graveyard_sources(state: &GameState) -> Vec<TriggerSource> {
    let mut sources = vec![];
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
    sources
}

/// CR 702.62a: suspend triggers from exile. The owner controls an ability
/// of a card in exile (CR 113.8).
fn exile_sources(state: &GameState) -> Vec<TriggerSource> {
    state
        .exile
        .iter()
        .filter_map(|source_id| {
            let card = state.objects.get(source_id)?;
            let abilities = card.definition.abilities.triggered_in(ZoneType::Exile);
            (!abilities.is_empty()).then(|| (*source_id, card.owner.clone(), abilities.to_vec()))
        })
        .collect()
}

fn stack_sources(state: &GameState) -> Vec<TriggerSource> {
    let mut sources = vec![];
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
    sources
}

/// Records an ability limited to once each step, batch of events or turn.
/// Returns false when it already triggered in that step, batch or turn.
fn claim_limited_trigger(
    state: &GameState,
    collected: &mut CollectedTriggers,
    ability: &TriggeredAbility,
    source_id: ObjectId,
    index: usize,
) -> bool {
    let key = (source_id, index);
    if ability.filters.contains(&TriggerFilter::OncePerStep) {
        let already = state.continuous_effects.triggered_this_step(
            state.turn_number,
            state.phase,
            source_id,
            index,
        ) || collected.once_per_step.contains(&key);
        if already {
            return false;
        }
        collected.once_per_step.push(key);
    }
    if ability.filters.contains(&TriggerFilter::OncePerBatch) {
        let already = state
            .batch_triggers
            .get(&key)
            .is_some_and(|action| *action == state.action_count)
            || collected.batch.contains(&key);
        if already {
            return false;
        }
        collected.batch.push(key);
    }
    if ability.filters.contains(&TriggerFilter::OncePerTurn) {
        let already = state.turn_trackers.once_per_turn_triggers.contains(&key)
            || collected.once_per_turn.contains(&key);
        if already {
            return false;
        }
        collected.once_per_turn.push(key);
    }
    true
}

fn collect_delayed_triggers(
    state: &GameState,
    event: &GameEvent,
    collected: &mut CollectedTriggers,
) {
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
            let mut trigger = pending_trigger(
                delayed.source_id,
                &delayed.controller,
                &delayed.effect,
                &delayed.filters,
                &delayed.description,
                event,
            );
            bind_event_epoch_in_effect(state, event, &mut trigger.effect);
            collected.triggers.push(trigger);
        }
    }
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
    bind_damage_amount(&mut effect, event);
    bind_burn_event(&mut effect, event);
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
