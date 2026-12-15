use super::declare_blockers;
use super::tests_support::{
    attack_and_move_to_blocks, block, declare_attackers_step, illegal_message, ALICE, BOB,
};
use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::pass_all;
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::add_creature;
use crate::game::state::{AnswerContinuation, DecisionAnswer, DecisionKind, GameState};

const DIVIDED_POWER: i32 = 4;

/// Alice attacks Bob with a 4/4, and Bob blocks it with two 2/2s. The game
/// moves on to the combat damage step.
fn double_block(state: &mut GameState) -> (ObjectId, ObjectId, ObjectId) {
    let attacker = add_creature(state, ALICE, DIVIDED_POWER, DIVIDED_POWER);
    let first = add_creature(state, BOB, 2, 2);
    let second = add_creature(state, BOB, 2, 2);
    attack_and_move_to_blocks(state, &[attacker]);
    declare_blockers(
        state,
        BOB,
        vec![block(first, attacker), block(second, attacker)],
    )
    .unwrap();
    pass_all(state).unwrap();
    (attacker, first, second)
}

fn points(target: ObjectId, amount: usize) -> Vec<SpellTarget> {
    vec![SpellTarget::Object(target); amount]
}

#[test]
fn the_attacking_player_divides_damage_among_two_blockers() {
    let mut state = declare_attackers_step();
    let (attacker, first, second) = double_block(&mut state);

    assert_eq!(state.phase, Phase::Combat(CombatStep::CombatDamage));
    let decision = state.pending_decision.clone().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert!(matches!(
        decision.continuation.answer,
        AnswerContinuation::CombatDamage { attacker: id } if id == attacker
    ));
    // CR 510.1c: without trample, only the blockers can get damage.
    assert_eq!(
        decision.kind,
        DecisionKind::ChooseObjects {
            min: DIVIDED_POWER as u32,
            max: DIVIDED_POWER as u32,
            legal: vec![SpellTarget::Object(first), SpellTarget::Object(second)],
            reveal_hidden: false,
            allow_repeats: true,
        }
    );
    // CR 510.2: no damage is dealt before the division is chosen.
    assert_eq!(state.objects[&attacker].damage_marked, 0);

    let mut division = points(first, 1);
    division.extend(points(second, 3));
    resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(division)).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.objects[&first].damage_marked, 1);
    assert!(state.battlefield.contains(&first));
    assert!(!state.battlefield.contains(&second));
    assert_eq!(state.objects[&attacker].damage_marked, 4);
}

#[test]
fn a_division_must_assign_all_the_damage() {
    let mut state = declare_attackers_step();
    let (_, first, _) = double_block(&mut state);

    let result = resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(points(first, 3)));

    assert!(!illegal_message(result).is_empty());
    assert!(state.pending_decision.is_some());
    assert_eq!(state.objects[&first].damage_marked, 0);
}

#[test]
fn only_the_attacking_player_divides_the_damage() {
    let mut state = declare_attackers_step();
    let (_, first, _) = double_block(&mut state);

    let result = resolve_choice(&mut state, BOB, DecisionAnswer::Objects(points(first, 4)));

    assert!(!illegal_message(result).is_empty());
    assert!(state.pending_decision.is_some());
}

#[test]
fn two_attackers_each_divide_before_any_damage_is_dealt() {
    let mut state = declare_attackers_step();
    let first_attacker = add_creature(&mut state, ALICE, 2, 2);
    let second_attacker = add_creature(&mut state, ALICE, 2, 2);
    let blockers: Vec<ObjectId> = (0..4)
        .map(|_| add_creature(&mut state, BOB, 1, 1))
        .collect();
    attack_and_move_to_blocks(&mut state, &[first_attacker, second_attacker]);
    declare_blockers(
        &mut state,
        BOB,
        vec![
            block(blockers[0], first_attacker),
            block(blockers[1], first_attacker),
            block(blockers[2], second_attacker),
            block(blockers[3], second_attacker),
        ],
    )
    .unwrap();
    pass_all(&mut state).unwrap();

    let mut division = points(blockers[0], 1);
    division.extend(points(blockers[1], 1));
    resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(division)).unwrap();
    assert!(state.pending_decision.is_some());
    assert!(blockers
        .iter()
        .all(|id| state.objects[id].damage_marked == 0));

    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(points(blockers[2], 2)),
    )
    .unwrap();

    assert!(state.pending_decision.is_none());
    for blocker in [blockers[0], blockers[1], blockers[2]] {
        assert!(!state.battlefield.contains(&blocker));
    }
    assert!(state.battlefield.contains(&blockers[3]));
}
