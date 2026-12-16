use super::tests_support::{resolve, ALICE};
use crate::engine::actions::cast_spell_with;
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::SymbolPayment;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

pub(super) fn paid(color: crate::game::mana::ManaType, count: usize) -> SymbolPayment {
    SymbolPayment {
        paid_with: vec![color; count],
    }
}

pub(super) fn cast_way(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    way: CastWay,
    targets: Vec<SpellTarget>,
) {
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id,
            targets: Some(targets),
            way: Some(way),
            ..Default::default()
        },
    )
    .unwrap();
}

/// Resolves the stack until it is empty and nothing waits on a decision.
pub(super) fn resolve_all(state: &mut GameState) {
    while !state.stack.is_empty() && state.pending_decision.is_none() {
        resolve(state);
    }
}

/// Passes both players until the next turn's upkeep begins, then puts the
/// rebound trigger on the stack.
pub(super) fn advance_to_alice_upkeep(state: &mut GameState) {
    let pass = |state: &mut GameState| {
        let priority = state.priority_player().id.clone();
        crate::engine::actions::pass_priority(state, &priority).unwrap();
    };
    let mut guard = 0;
    while !(state.phase == Phase::Beginning(BeginningStep::Upkeep)
        && state.active_player().id == ALICE)
    {
        pass(state);
        guard += 1;
        assert!(guard < 60, "the game did not reach Alice's upkeep");
    }
    while state.pending_decision.is_none() {
        pass(state);
        guard += 1;
        assert!(guard < 100, "the rebound offer never came");
    }
}

pub(super) fn is_creature(state: &GameState, object_id: ObjectId) -> bool {
    state
        .effective_card(object_id)
        .is_some_and(|card| card.card_types.contains(&CardType::Creature))
}
