use super::tests_support::custom_permanent;
use super::tokens;
use crate::engine::actions::combat::declare_blockers;
use crate::engine::actions::tests_support::pass_all;
use crate::engine::actions::ActionError;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{BlockerInfo, GameState};

pub(super) fn food(state: &mut GameState, owner: &str) -> ObjectId {
    custom_permanent(state, owner, CardDefinition::from(tokens::food()))
}

pub(super) fn foods(state: &GameState, controller: &str) -> usize {
    state
        .battlefield
        .iter()
        .filter(|id| {
            let card = &state.objects[*id];
            card.definition.name == "Food" && card.controller() == controller
        })
        .count()
}

pub(super) fn pool(state: &GameState, player_id: &str, mana_type: ManaType) -> u32 {
    state
        .get_player(player_id)
        .unwrap()
        .mana_pool
        .available(mana_type)
}

pub(super) fn minus_one_counters(state: &GameState, object_id: ObjectId) -> u32 {
    state.objects[&object_id].counter_count(&CounterType::minus_one_minus_one())
}

/// Both players pass until the declare blockers step, then `player_id`
/// declares `blocker` as a blocker of `attacker`.
pub(super) fn block(
    state: &mut GameState,
    player_id: &str,
    blocker: ObjectId,
    attacker: ObjectId,
) -> Result<(), ActionError> {
    while state.phase != Phase::Combat(CombatStep::DeclareBlockers) {
        pass_all(state).unwrap();
    }
    declare_blockers(
        state,
        player_id,
        vec![BlockerInfo {
            object_id: blocker,
            blocking: attacker,
            removed: false,
        }],
    )
}

/// Makes Bob the active player with priority in his main phase.
pub(super) fn bobs_turn(state: &mut GameState) {
    state.active_player_index = 1;
    state.priority_index = 1;
}

pub(super) fn bob_has_priority(state: &mut GameState) {
    state.priority_index = 1;
}
