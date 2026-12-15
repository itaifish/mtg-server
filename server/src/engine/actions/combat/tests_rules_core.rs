use std::collections::BTreeSet;

use super::tests_support::{
    attack_and_move_to_blocks, attack_bob, declare_attackers_step, give_keyword, illegal_message,
    ALICE, BOB,
};
use super::{declare_attackers, CANNOT_ATTACK_SELF};
use crate::engine::actions::pass_priority;
use crate::game::card::{CardDefinition, CardType};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, BlockerInfo, CombatState, GameState};
use crate::game::zone::ZoneType;

fn set_combat(state: &mut GameState, attacker: u64, blockers: &[u64], target: AttackTarget) {
    state.combat = Some(CombatState {
        attackers: vec![AttackerInfo {
            object_id: attacker,
            target,
        }],
        blockers: blockers
            .iter()
            .map(|&object_id| BlockerInfo {
                object_id,
                blocking: attacker,
            })
            .collect(),
        blockers_declared: true,
        dealt_first_strike: BTreeSet::new(),
    });
    state.phase = Phase::Combat(CombatStep::CombatDamage);
}

#[test]
fn player_cannot_attack_themself() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);

    let result = declare_attackers(
        &mut state,
        ALICE,
        vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(ALICE.into()),
        }],
    );

    assert_eq!(illegal_message(result), CANNOT_ATTACK_SELF);
    assert!(!state.objects[&attacker].tapped);
    assert!(state.combat.is_none());
}

#[test]
fn creature_can_attack_a_planeswalker_and_removes_loyalty() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 3, 3);
    let planeswalker = add_object(
        &mut state,
        BOB,
        CardDefinition {
            name: "Ajani".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(4),
            ..Default::default()
        },
    );
    state.move_object(planeswalker, ZoneType::Battlefield);

    declare_attackers(
        &mut state,
        ALICE,
        vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Planeswalker(planeswalker),
        }],
    )
    .unwrap();
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();

    assert_eq!(state.objects[&planeswalker].loyalty_counters, 1);
}

#[test]
fn priority_cannot_skip_blockers_before_the_defender_declares() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);

    pass_priority(&mut state, ALICE).unwrap();
    assert!(state.has_priority(BOB));

    let result = pass_priority(&mut state, BOB);

    assert_eq!(
        illegal_message(result),
        crate::engine::actions::priority::BLOCKERS_NOT_DECLARED
    );
    assert_eq!(state.phase, Phase::Combat(CombatStep::DeclareBlockers));

    super::declare_blockers(
        &mut state,
        BOB,
        vec![super::BlockerInfo {
            object_id: blocker,
            blocking: attacker,
        }],
    )
    .unwrap();
    assert!(state.combat.as_ref().unwrap().blockers_declared);
}

#[test]
fn haste_lets_a_summoning_sick_creature_attack() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    state.objects.get_mut(&attacker).unwrap().summoning_sick = true;
    give_keyword(&mut state, attacker, Keyword::Haste);

    declare_attackers(&mut state, ALICE, vec![attack_bob(attacker)]).unwrap();

    assert!(state.combat.is_some());
}

#[test]
fn trample_assigns_lethal_to_each_blocker_and_excess_to_the_player() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 6, 6);
    give_keyword(&mut state, attacker, Keyword::Trample);
    let first = add_creature(&mut state, BOB, 2, 2);
    let second = add_creature(&mut state, BOB, 3, 3);
    set_combat(
        &mut state,
        attacker,
        &[first, second],
        AttackTarget::Player(BOB.into()),
    );

    state.deal_combat_damage();

    assert_eq!(state.objects[&first].damage_marked, 2);
    assert_eq!(state.objects[&second].damage_marked, 3);
    assert_eq!(state.get_player(BOB).unwrap().life_total, 19);
}

#[test]
fn trample_with_deathtouch_assigns_one_damage_to_each_blocker() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 5, 5);
    give_keyword(&mut state, attacker, Keyword::Trample);
    give_keyword(&mut state, attacker, Keyword::Deathtouch);
    let first = add_creature(&mut state, BOB, 4, 4);
    let second = add_creature(&mut state, BOB, 4, 4);
    set_combat(
        &mut state,
        attacker,
        &[first, second],
        AttackTarget::Player(BOB.into()),
    );

    state.deal_combat_damage();

    assert_eq!(state.objects[&first].damage_marked, 1);
    assert_eq!(state.objects[&second].damage_marked, 1);
    assert_eq!(state.get_player(BOB).unwrap().life_total, 17);
}

#[test]
fn trample_does_not_reach_the_player_when_blockers_take_all_the_damage() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 3, 3);
    give_keyword(&mut state, attacker, Keyword::Trample);
    let first = add_creature(&mut state, BOB, 2, 2);
    let second = add_creature(&mut state, BOB, 3, 3);
    set_combat(
        &mut state,
        attacker,
        &[first, second],
        AttackTarget::Player(BOB.into()),
    );

    state.deal_combat_damage();

    assert_eq!(state.objects[&first].damage_marked, 2);
    assert_eq!(state.objects[&second].damage_marked, 1);
    assert_eq!(state.get_player(BOB).unwrap().life_total, 20);
}
