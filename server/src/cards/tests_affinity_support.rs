use super::tests_support::{answer, object_named, resolve};
use crate::engine::actions::cast_spell_with;
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::counter::CounterType;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

/// One payment of `amount` mana of one type for one symbol.
pub(super) fn paid(mana: ManaType, amount: u32) -> SymbolPayment {
    SymbolPayment {
        paid_with: vec![mana; amount as usize],
    }
}

/// The index of `label` among the options of the pending mode choice.
pub(super) fn option_index(state: &GameState, label: &str) -> u32 {
    match &state.pending_decision.as_ref().expect("a decision").kind {
        DecisionKind::ChooseMode { options, .. } => options
            .iter()
            .position(|option| option == label)
            .unwrap_or_else(|| panic!("{label} is not one of {options:?}"))
            as u32,
        other => panic!("expected a mode choice, got {other:?}"),
    }
}

/// Answers the pending mode choice with the option named `label`, or the
/// pending object choice with the first object named `label`.
pub(super) fn choose(state: &mut GameState, player_id: &str, label: &str) {
    let choice = match &state.pending_decision.as_ref().expect("a decision").kind {
        DecisionKind::ChooseObjects { .. } => {
            DecisionAnswer::Objects(vec![object_named(state, label)])
        }
        _ => DecisionAnswer::Modes(vec![option_index(state, label)]),
    };
    answer(state, player_id, choice);
}

pub(super) fn plus_one_counters(state: &GameState, object_id: ObjectId) -> u32 {
    state.objects[&object_id].counter_count(&CounterType::plus_one_plus_one())
}

/// Casts the card a chosen way and pays from the mana pool.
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

pub(super) fn is_on_battlefield(state: &GameState, object_id: ObjectId) -> bool {
    state.battlefield.contains(&object_id)
}
