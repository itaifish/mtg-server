use super::tests_support::answer;
use crate::engine::actions::check_state_and_triggers;
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

pub(super) const FOREST: &str = "Forest";
pub(super) const BEARS: &str = "Grizzly Bears";

pub(super) fn choose_objects(state: &mut GameState, player_id: &str, chosen: &[ObjectId]) {
    let objects = chosen.iter().copied().map(SpellTarget::Object).collect();
    answer(state, player_id, DecisionAnswer::Objects(objects));
}

pub(super) fn offered(state: &GameState) -> Vec<ObjectId> {
    match &state.pending_decision.as_ref().expect("a decision").kind {
        DecisionKind::ChooseObjects { legal, .. } => legal
            .iter()
            .filter_map(|target| match target {
                SpellTarget::Object(object_id) => Some(*object_id),
                SpellTarget::Player(_) => None,
            })
            .collect(),
        other => panic!("expected an object choice, got {other:?}"),
    }
}

pub(super) fn offered_names(state: &GameState) -> Vec<String> {
    match &state.pending_decision.as_ref().expect("a decision").kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected a mode choice, got {other:?}"),
    }
}

pub(super) fn start_next_upkeep(state: &mut GameState) {
    state.phase = Phase::Beginning(BeginningStep::Untap);
    state.advance_phase();
    check_state_and_triggers(state);
}

pub(super) fn library_bottom(state: &GameState, owner: &str, count: usize) -> Vec<ObjectId> {
    state.player_zones[owner]
        .library
        .iter()
        .take(count)
        .copied()
        .collect()
}
