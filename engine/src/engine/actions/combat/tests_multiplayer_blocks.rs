use super::tests_support::{block, declare_attackers_step, illegal_message, ALICE, BOB};
use super::{
    declare_attackers, declare_blockers, ATTACKER_NOT_ATTACKING_YOU, BLOCKERS_ALREADY_DECLARED,
};
use crate::engine::actions::tests_support::pass_all;
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::add_creature;
use crate::game::state::{AttackTarget, AttackerInfo, GameState, Player};

const CAROL: &str = "carol";

fn attack(object_id: ObjectId, player_id: &str) -> AttackerInfo {
    AttackerInfo {
        object_id,
        target: AttackTarget::Player(player_id.into()),
    }
}

/// Alice attacks Bob with one creature and Carol with another.
fn attack_two_players(state: &mut GameState) -> (ObjectId, ObjectId) {
    state.add_player(Player::new(CAROL, "Carol"));
    let at_bob = add_creature(state, ALICE, 2, 2);
    let at_carol = add_creature(state, ALICE, 2, 2);
    declare_attackers(
        state,
        ALICE,
        vec![attack(at_bob, BOB), attack(at_carol, CAROL)],
    )
    .unwrap();
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    (at_bob, at_carol)
}

#[test]
fn each_defending_player_declares_blockers() {
    let mut state = declare_attackers_step();
    let (at_bob, at_carol) = attack_two_players(&mut state);
    let bob_blocker = add_creature(&mut state, BOB, 1, 1);
    let carol_blocker = add_creature(&mut state, CAROL, 1, 1);

    declare_blockers(&mut state, BOB, vec![block(bob_blocker, at_bob)]).unwrap();
    assert!(!state.combat.as_ref().unwrap().blockers_declared);
    assert_eq!(
        illegal_message(declare_blockers(&mut state, BOB, vec![])),
        BLOCKERS_ALREADY_DECLARED
    );

    declare_blockers(&mut state, CAROL, vec![block(carol_blocker, at_carol)]).unwrap();

    let combat = state.combat.as_ref().unwrap();
    assert!(combat.blockers_declared);
    assert_eq!(combat.blockers.len(), 2);
    pass_all(&mut state).unwrap();
    assert_eq!(state.phase, Phase::Combat(CombatStep::CombatDamage));
}

#[test]
fn a_player_cannot_block_an_attacker_that_attacks_someone_else() {
    let mut state = declare_attackers_step();
    let (_, at_carol) = attack_two_players(&mut state);
    let bob_blocker = add_creature(&mut state, BOB, 1, 1);

    let result = declare_blockers(&mut state, BOB, vec![block(bob_blocker, at_carol)]);

    assert_eq!(illegal_message(result), ATTACKER_NOT_ATTACKING_YOU);
}
