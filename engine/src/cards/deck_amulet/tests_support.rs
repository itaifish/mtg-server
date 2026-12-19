use crate::cards::tests_support::{in_hand, resolve, ALICE};
use crate::engine::actions::check_state_and_triggers;
use crate::engine::actions::etb::put_on_battlefield;
use crate::game::card::ObjectId;
use crate::game::state::{DecisionKind, GameState};

/// Puts Primeval Titan onto the battlefield and resolves its enters
/// trigger up to the library search.
pub(super) fn enter_primeval_titan(state: &mut GameState) -> ObjectId {
    let titan = in_hand(state, ALICE, "Primeval Titan");
    put_on_battlefield(state, titan, false);
    check_state_and_triggers(state);
    resolve(state);
    titan
}

/// The options of the pending choice of modes.
pub(super) fn mode_options(state: &GameState) -> Vec<String> {
    match state
        .pending_decision
        .as_ref()
        .map(|decision| &decision.kind)
    {
        Some(DecisionKind::ChooseMode { options, .. }) => options.clone(),
        other => panic!("a choice of modes is pending, not {other:?}"),
    }
}
