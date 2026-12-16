use super::tests_support::{answer, object};
use crate::game::card::ObjectId;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

/// The objects the pending decision lets its player choose.
pub(super) fn legal_objects(state: &GameState) -> Vec<ObjectId> {
    match &state.pending_decision.as_ref().expect("a decision").kind {
        DecisionKind::ChooseObjects { legal, .. } => legal
            .iter()
            .filter_map(|target| match target {
                SpellTarget::Object(object_id) => Some(*object_id),
                SpellTarget::Player(_) => None,
            })
            .collect(),
        other => panic!("expected a choice of objects, got {other:?}"),
    }
}

/// Answers the pending choice of objects with `chosen`.
pub(super) fn choose_objects(state: &mut GameState, player_id: &str, chosen: &[ObjectId]) {
    let targets = chosen.iter().copied().map(object).collect();
    answer(state, player_id, DecisionAnswer::Objects(targets));
}

pub(super) fn library(state: &GameState, owner: &str) -> Vec<ObjectId> {
    state.player_zones[owner].library.clone()
}

pub(super) fn is_tapped(state: &GameState, object_id: ObjectId) -> bool {
    state.objects[&object_id].tapped
}
