use crate::game::card::{ObjectId, PlayerId};
use crate::game::event::PendingTrigger;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

const ORDER_PROMPT: &str = "Order your triggered abilities for the stack. The first goes on the stack first, so it resolves last";
const FIRST_PROMPT: &str = "Choose the triggered ability to put on the stack next. It resolves after the ones you put on the stack later";
const ORDER_CHOICE_MINIMUM: usize = 2;
const ONE_CHOICE: u32 = 1;
const UNKNOWN_SOURCE: &str = "Unknown";
const NONE_PLACED: usize = 0;

/// CR 603.3b: asks the player to order the abilities they control that wait
/// to go on the stack. When one source has two different abilities waiting,
/// the player picks the abilities one at a time. Otherwise the player orders
/// the sources, and the abilities of one source keep the order they
/// triggered in. Returns whether the game now waits on the answer.
pub(super) fn ask_trigger_order(state: &mut GameState, player_id: &PlayerId) -> bool {
    if state.triggers_ordered_by.as_ref() == Some(player_id) {
        return false;
    }
    if has_source_with_different_abilities(state, player_id) {
        return ask_next_trigger(state, player_id, NONE_PLACED);
    }
    let sources = trigger_sources(state, player_id);
    if sources.len() < ORDER_CHOICE_MINIMUM {
        return false;
    }
    state.pending_decision = Some(PendingDecision {
        player_id: player_id.clone(),
        kind: DecisionKind::OrderObjects { objects: sources },
        prompt: ORDER_PROMPT.into(),
        continuation: Continuation::after(AnswerContinuation::TriggerOrder),
    });
    true
}

/// Forgets the chosen order once the player who chose it has no ability left
/// to put on the stack.
pub(super) fn clear_finished_order(state: &mut GameState) {
    let finished = state.triggers_ordered_by.as_ref().is_some_and(|player_id| {
        !state
            .pending_triggers
            .iter()
            .any(|trigger| trigger.controller == *player_id)
    });
    if finished {
        state.triggers_ordered_by = None;
    }
}

/// CR 603.3b: the player's abilities take the order of their sources in
/// `order`. The abilities of other players keep their places.
pub(crate) fn apply_trigger_order(state: &mut GameState, player_id: &PlayerId, order: &[ObjectId]) {
    let slots: Vec<usize> = state
        .pending_triggers
        .iter()
        .enumerate()
        .filter(|(_, trigger)| trigger.controller == *player_id)
        .map(|(index, _)| index)
        .collect();
    let mut ordered: Vec<_> = slots
        .iter()
        .map(|&index| state.pending_triggers[index].clone())
        .collect();
    ordered.sort_by_key(|trigger| {
        order
            .iter()
            .position(|source| *source == trigger.source_id)
            .unwrap_or(order.len())
    });
    for (index, trigger) in slots.into_iter().zip(ordered) {
        state.pending_triggers[index] = trigger;
    }
    state.triggers_ordered_by = Some(player_id.clone());
}

fn trigger_sources(state: &GameState, player_id: &PlayerId) -> Vec<ObjectId> {
    let mut sources = vec![];
    for trigger in &state.pending_triggers {
        if trigger.controller == *player_id && !sources.contains(&trigger.source_id) {
            sources.push(trigger.source_id);
        }
    }
    sources
}

fn triggers_of<'a>(state: &'a GameState, player_id: &PlayerId) -> Vec<&'a PendingTrigger> {
    state
        .pending_triggers
        .iter()
        .filter(|trigger| trigger.controller == *player_id)
        .collect()
}

/// The same ability of the same source, triggered more than once, such as
/// Valakut for each of three Mountains.
fn same_ability(first: &PendingTrigger, second: &PendingTrigger) -> bool {
    first.source_id == second.source_id && first.description == second.description
}

/// CR 603.3b: one source with two different abilities waiting, such as the
/// two enter abilities of an evoked Solitude, has an order that matters.
/// Ordering by source cannot tell them apart.
fn has_source_with_different_abilities(state: &GameState, player_id: &PlayerId) -> bool {
    let triggers = triggers_of(state, player_id);
    triggers.iter().enumerate().any(|(index, trigger)| {
        triggers[index + 1..]
            .iter()
            .any(|other| other.source_id == trigger.source_id && !same_ability(trigger, other))
    })
}

/// CR 603.3b: asks which of the player's abilities after the first `placed`
/// goes on the stack next. When the rest are all the same ability, their
/// order does not matter, and the player's order is settled.
fn ask_next_trigger(state: &mut GameState, player_id: &PlayerId, placed: usize) -> bool {
    let triggers = triggers_of(state, player_id);
    let rest = triggers.get(placed..).unwrap_or_default();
    let differ = rest
        .split_first()
        .is_some_and(|(first, others)| others.iter().any(|other| !same_ability(first, other)));
    if !differ {
        state.triggers_ordered_by = Some(player_id.clone());
        return false;
    }
    let options = rest
        .iter()
        .map(|trigger| {
            let source = state
                .objects
                .get(&trigger.source_id)
                .map_or(UNKNOWN_SOURCE, |card| card.definition.name.as_str());
            format!("{source}: {}", trigger.description)
        })
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id: player_id.clone(),
        kind: DecisionKind::ChooseMode {
            min: ONE_CHOICE,
            max: ONE_CHOICE,
            options,
        },
        prompt: FIRST_PROMPT.into(),
        continuation: Continuation::after(AnswerContinuation::TriggerFirst { placed }),
    });
    true
}

/// CR 603.3b: the player's ability at place `placed + option` moves to place
/// `placed`, and the player is asked about the next place.
pub(crate) fn place_trigger_first(
    state: &mut GameState,
    player_id: &PlayerId,
    placed: usize,
    option: usize,
) {
    let slots: Vec<usize> = state
        .pending_triggers
        .iter()
        .enumerate()
        .filter(|(_, trigger)| trigger.controller == *player_id)
        .map(|(index, _)| index)
        .collect();
    let mut mine: Vec<PendingTrigger> = slots
        .iter()
        .map(|&index| state.pending_triggers[index].clone())
        .collect();
    if placed + option < mine.len() {
        let chosen = mine.remove(placed + option);
        mine.insert(placed, chosen);
    }
    for (index, trigger) in slots.into_iter().zip(mine) {
        state.pending_triggers[index] = trigger;
    }
    ask_next_trigger(state, player_id, placed + 1);
}
