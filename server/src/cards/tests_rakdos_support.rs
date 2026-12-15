use super::tests_support::{answer, resolve};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

/// Answers the pending decision with its first choice: yes, the first
/// legal objects, the lowest number, the first modes, the given order.
pub(super) fn answer_first(state: &mut GameState) {
    let decision = state.pending_decision.as_ref().expect("a decision");
    let player_id = decision.player_id.clone();
    let first = match &decision.kind {
        DecisionKind::YesNo => DecisionAnswer::YesNo(true),
        DecisionKind::ChooseObjects { min, legal, .. } => {
            DecisionAnswer::Objects(legal.iter().take(*min as usize).cloned().collect())
        }
        DecisionKind::ChooseNumber { min, .. } => DecisionAnswer::Number(*min),
        DecisionKind::ChooseMode { min, .. } => DecisionAnswer::Modes((0..*min).collect()),
        DecisionKind::OrderObjects { objects } => DecisionAnswer::Order(objects.clone()),
    };
    answer(state, &player_id, first);
}

/// Resolves the stack and answers every decision with its first choice
/// until nothing is left to do.
pub(super) fn settle(state: &mut GameState) {
    loop {
        if state.pending_decision.is_some() {
            answer_first(state);
        } else if !state.stack.is_empty() {
            resolve(state);
        } else {
            return;
        }
    }
}
