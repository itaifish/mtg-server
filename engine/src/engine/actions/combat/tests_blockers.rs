use super::tests_support::{
    attack_and_move_to_blocks, block, declare_attackers_step, give_keyword, illegal_message, ALICE,
    BOB,
};
use super::{
    declare_blockers, BLOCKER_CANNOT_BLOCK_FLYING, BLOCKER_DECLARED_TWICE,
    MENACE_NEEDS_TWO_BLOCKERS,
};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::state::tests_helper::add_creature;

#[test]
fn creature_cannot_block_two_attackers() {
    let mut state = declare_attackers_step();
    let first_attacker = add_creature(&mut state, ALICE, 2, 2);
    let second_attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[first_attacker, second_attacker]);

    let result = declare_blockers(
        &mut state,
        BOB,
        vec![
            block(blocker, first_attacker),
            block(blocker, second_attacker),
        ],
    );

    assert_eq!(illegal_message(result), BLOCKER_DECLARED_TWICE);
    let combat = state.combat.as_ref().unwrap();
    assert!(combat.blockers.is_empty());
    assert!(!combat.blockers_declared);
}

#[test]
fn creature_without_flying_or_reach_cannot_block_a_flyer() {
    let mut state = declare_attackers_step();
    let flyer = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, flyer, Keyword::Flying);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[flyer]);

    let result = declare_blockers(&mut state, BOB, vec![block(blocker, flyer)]);

    assert_eq!(illegal_message(result), BLOCKER_CANNOT_BLOCK_FLYING);
}

#[test]
fn creature_with_flying_or_reach_can_block_a_flyer() {
    for keyword in [Keyword::Flying, Keyword::Reach] {
        let mut state = declare_attackers_step();
        let flyer = add_creature(&mut state, ALICE, 2, 2);
        give_keyword(&mut state, flyer, Keyword::Flying);
        let blocker = add_creature(&mut state, BOB, 2, 2);
        give_keyword(&mut state, blocker, keyword.clone());
        attack_and_move_to_blocks(&mut state, &[flyer]);

        let result = declare_blockers(&mut state, BOB, vec![block(blocker, flyer)]);

        assert!(result.is_ok(), "{keyword:?}");
    }
}

#[test]
fn creature_with_flying_can_block_a_creature_without_flying() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    give_keyword(&mut state, blocker, Keyword::Flying);
    attack_and_move_to_blocks(&mut state, &[attacker]);

    declare_blockers(&mut state, BOB, vec![block(blocker, attacker)]).unwrap();
}

#[test]
fn flying_counter_makes_the_attacker_a_flyer() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    state
        .objects
        .get_mut(&attacker)
        .unwrap()
        .add_counters(CounterType::Flying, 1);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);

    let result = declare_blockers(&mut state, BOB, vec![block(blocker, attacker)]);

    assert_eq!(illegal_message(result), BLOCKER_CANNOT_BLOCK_FLYING);
}

#[test]
fn one_creature_cannot_block_a_creature_with_menace() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, attacker, Keyword::Menace);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);

    let result = declare_blockers(&mut state, BOB, vec![block(blocker, attacker)]);

    assert_eq!(illegal_message(result), MENACE_NEEDS_TWO_BLOCKERS);
    assert!(!state.combat.as_ref().unwrap().blockers_declared);
}

#[test]
fn two_creatures_can_block_a_creature_with_menace() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, attacker, Keyword::Menace);
    let first_blocker = add_creature(&mut state, BOB, 2, 2);
    let second_blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);

    declare_blockers(
        &mut state,
        BOB,
        vec![
            block(first_blocker, attacker),
            block(second_blocker, attacker),
        ],
    )
    .unwrap();

    assert_eq!(state.combat.as_ref().unwrap().blockers.len(), 2);
}

#[test]
fn creature_with_menace_can_go_unblocked() {
    let mut state = declare_attackers_step();
    let menace_attacker = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, menace_attacker, Keyword::Menace);
    let other_attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[menace_attacker, other_attacker]);

    declare_blockers(&mut state, BOB, vec![block(blocker, other_attacker)]).unwrap();
}
