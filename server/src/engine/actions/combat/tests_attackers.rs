use super::tests_support::{
    attack_bob, declare_attackers_step, give_keyword, illegal_message, ALICE, BOB,
};
use super::{
    declare_attackers, ATTACKERS_ALREADY_DECLARED, ATTACKER_DECLARED_TWICE, ATTACKER_HAS_DEFENDER,
    NOT_ACTIVE_PLAYER,
};
use crate::engine::actions::pass_priority;
use crate::game::counter::CounterType;
use crate::game::event::TriggerEvent;
use crate::game::keyword::Keyword;
use crate::game::state::tests_helper::{add_creature, add_watcher};

#[test]
fn creature_declared_as_an_attacker_twice_is_rejected() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);

    let result = declare_attackers(
        &mut state,
        ALICE,
        vec![attack_bob(attacker), attack_bob(attacker)],
    );

    assert_eq!(illegal_message(result), ATTACKER_DECLARED_TWICE);
    assert!(!state.objects[&attacker].tapped);
    assert!(state.combat.is_none());
}

#[test]
fn creature_with_defender_cannot_attack() {
    let mut state = declare_attackers_step();
    let wall = add_creature(&mut state, ALICE, 0, 4);
    give_keyword(&mut state, wall, Keyword::Defender);

    let result = declare_attackers(&mut state, ALICE, vec![attack_bob(wall)]);

    assert_eq!(illegal_message(result), ATTACKER_HAS_DEFENDER);
    assert!(state.combat.is_none());
}

#[test]
fn illegal_attacker_leaves_the_other_attackers_untapped() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let wall = add_creature(&mut state, ALICE, 0, 4);
    give_keyword(&mut state, wall, Keyword::Defender);

    let result = declare_attackers(
        &mut state,
        ALICE,
        vec![attack_bob(attacker), attack_bob(wall)],
    );

    assert!(result.is_err());
    assert!(!state.objects[&attacker].tapped);
}

#[test]
fn attacker_with_vigilance_stays_untapped() {
    let mut state = declare_attackers_step();
    let vigilant = add_creature(&mut state, ALICE, 2, 2);
    let other = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, vigilant, Keyword::Vigilance);

    declare_attackers(
        &mut state,
        ALICE,
        vec![attack_bob(vigilant), attack_bob(other)],
    )
    .unwrap();

    assert!(!state.objects[&vigilant].tapped);
    assert!(state.objects[&other].tapped);
}

#[test]
fn vigilance_counter_keeps_the_attacker_untapped() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    state
        .objects
        .get_mut(&attacker)
        .unwrap()
        .add_counters(CounterType::Vigilance, 1);

    declare_attackers(&mut state, ALICE, vec![attack_bob(attacker)]).unwrap();

    assert!(!state.objects[&attacker].tapped);
}

#[test]
fn player_who_is_not_active_cannot_declare_attackers() {
    let mut state = declare_attackers_step();
    let bobs_creature = add_creature(&mut state, BOB, 2, 2);
    pass_priority(&mut state, ALICE).unwrap();
    assert!(state.has_priority(BOB));

    let result = declare_attackers(&mut state, BOB, vec![attack_bob(bobs_creature)]);

    assert_eq!(illegal_message(result), NOT_ACTIVE_PLAYER);
    assert!(!state.objects[&bobs_creature].tapped);
}

#[test]
fn attackers_are_declared_once_per_combat() {
    let mut state = declare_attackers_step();
    let first = add_creature(&mut state, ALICE, 2, 2);
    let second = add_creature(&mut state, ALICE, 2, 2);
    declare_attackers(&mut state, ALICE, vec![attack_bob(first)]).unwrap();

    let result = declare_attackers(&mut state, ALICE, vec![attack_bob(second)]);

    assert_eq!(illegal_message(result), ATTACKERS_ALREADY_DECLARED);
    assert!(!state.objects[&second].tapped);
    assert_eq!(state.combat.as_ref().unwrap().attackers.len(), 1);
}

#[test]
fn attack_trigger_needs_at_least_one_attacker() {
    let mut state = declare_attackers_step();
    add_watcher(&mut state, ALICE, TriggerEvent::Attacks, vec![]);

    declare_attackers(&mut state, ALICE, vec![]).unwrap();

    assert_eq!(state.stack.len(), 0);
}

#[test]
fn attack_trigger_goes_on_the_stack_when_a_creature_attacks() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    add_watcher(&mut state, ALICE, TriggerEvent::Attacks, vec![]);

    declare_attackers(&mut state, ALICE, vec![attack_bob(attacker)]).unwrap();

    assert_eq!(state.stack.len(), 1);
}
