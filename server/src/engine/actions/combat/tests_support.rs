use super::declare_attackers;
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::{AttackTarget, AttackerInfo, BlockerInfo, GameState};

pub const ALICE: &str = "alice";
pub const BOB: &str = "bob";

/// Alice is the active player and has priority.
pub fn declare_attackers_step() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    state
}

pub fn attack_bob(object_id: ObjectId) -> AttackerInfo {
    AttackerInfo {
        object_id,
        target: AttackTarget::Player(BOB.into()),
    }
}

pub fn block(object_id: ObjectId, blocking: ObjectId) -> BlockerInfo {
    BlockerInfo {
        object_id,
        blocking,
        removed: false,
    }
}

/// Alice attacks Bob with `attackers`, then the game moves to the declare
/// blockers step with Alice holding priority.
pub fn attack_and_move_to_blocks(state: &mut GameState, attackers: &[ObjectId]) {
    let attackers = attackers.iter().copied().map(attack_bob).collect();
    declare_attackers(state, ALICE, attackers).unwrap();
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
}

pub fn give_keyword(state: &mut GameState, object_id: ObjectId, keyword: Keyword) {
    state
        .objects
        .get_mut(&object_id)
        .unwrap()
        .keywords
        .insert(keyword, 1);
}

pub fn illegal_message(result: Result<(), ActionError>) -> String {
    match result {
        Err(ActionError::Illegal(message)) => message,
        other => panic!("expected an illegal action, got {other:?}"),
    }
}
