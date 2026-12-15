use super::declare_blockers;
use super::tests_support::{attack_and_move_to_blocks, block, declare_attackers_step, ALICE, BOB};
use crate::engine::actions::pass_priority;
use crate::game::event::TriggerEvent;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_creature, add_watcher};
use crate::game::state::AutoPassMode;

const LETHAL_DAMAGE: u32 = 2;

#[test]
fn defending_player_declares_blockers_without_priority() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);
    assert!(state.has_priority(ALICE));

    declare_blockers(&mut state, BOB, vec![block(blocker, attacker)]).unwrap();

    assert!(state.combat.as_ref().unwrap().blockers_declared);
}

#[test]
fn active_player_gets_priority_after_blockers_are_declared() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);
    pass_priority(&mut state, ALICE).unwrap();
    assert!(state.has_priority(BOB));

    declare_blockers(&mut state, BOB, vec![block(blocker, attacker)]).unwrap();

    assert!(state.has_priority(ALICE));
    assert!(state.players_passed.is_empty());
    assert_eq!(state.phase, Phase::Combat(CombatStep::DeclareBlockers));
}

#[test]
fn state_based_actions_are_performed_after_blockers_are_declared() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let damaged = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);
    state.objects.get_mut(&damaged).unwrap().damage_marked = LETHAL_DAMAGE;

    declare_blockers(&mut state, BOB, vec![]).unwrap();

    assert!(!state.battlefield.contains(&damaged));
    assert!(state.player_zones[BOB].graveyard.contains(&damaged));
}

#[test]
fn waiting_triggers_go_on_the_stack_after_blockers_are_declared() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    add_watcher(&mut state, BOB, TriggerEvent::LifeLost, vec![]);
    attack_and_move_to_blocks(&mut state, &[attacker]);
    state.lose_life(BOB, 1);
    assert_eq!(state.pending_triggers.len(), 1);

    declare_blockers(&mut state, BOB, vec![]).unwrap();

    assert!(state.pending_triggers.is_empty());
    assert_eq!(state.stack.len(), 1);
}

#[test]
fn auto_pass_of_the_active_player_applies_after_blockers_are_declared() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);
    state.set_auto_pass(ALICE, AutoPassMode::UntilPhase(Phase::PostcombatMain));

    declare_blockers(&mut state, BOB, vec![block(blocker, attacker)]).unwrap();

    assert!(state.has_priority(BOB));
    assert_eq!(state.phase, Phase::Combat(CombatStep::DeclareBlockers));
}
