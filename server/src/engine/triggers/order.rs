use crate::game::card::{ObjectId, PlayerId};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

const ORDER_PROMPT: &str = "Order your triggered abilities for the stack. The first goes on the stack first, so it resolves last";
const ORDER_CHOICE_MINIMUM: usize = 2;

/// CR 603.3b: asks the player to order the abilities they control that wait
/// to go on the stack. Abilities with one source keep the order they
/// triggered in. Returns whether the game now waits on the answer.
pub(super) fn ask_trigger_order(state: &mut GameState, player_id: &PlayerId) -> bool {
    if state.triggers_ordered_by.as_ref() == Some(player_id) {
        return false;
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
