use super::{AttackTarget, AttackerInfo, BlockerInfo};
use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::tests_support::{ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_creature, two_player_game};
use crate::game::state::GameState;

const STARTING_LIFE: i32 = 20;

fn blocked_attack(state: &mut GameState) -> (ObjectId, ObjectId) {
    let attacker = add_creature(state, ALICE, 2, 2);
    let blocker = add_creature(state, BOB, 2, 2);
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    declare_attackers(
        state,
        ALICE,
        vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(BOB.to_string()),
        }],
    )
    .unwrap();
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    declare_blockers(
        state,
        BOB,
        vec![BlockerInfo {
            object_id: blocker,
            blocking: attacker,
            removed: false,
        }],
    )
    .unwrap();
    (attacker, blocker)
}

// CR 701.19a, 509.1h
#[test]
fn an_attacker_stays_blocked_when_its_blocker_regenerates() {
    let mut state = two_player_game();
    let (attacker, blocker) = blocked_attack(&mut state);
    state.add_regeneration_shield(blocker);

    assert!(!state.destroy(blocker));

    assert!(state.objects[&blocker].tapped);
    assert!(state.combat.as_ref().unwrap().blockers[0].removed);
    assert!(state.unblocked_attackers_of(ALICE).is_empty());
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();
    assert_eq!(state.get_player(BOB).unwrap().life_total, STARTING_LIFE);
    assert_eq!(state.objects[&attacker].damage_marked, 0);
    assert_eq!(state.objects[&blocker].damage_marked, 0);
}

// CR 701.19a
#[test]
fn an_attacker_that_regenerates_leaves_combat() {
    let mut state = two_player_game();
    let (attacker, blocker) = blocked_attack(&mut state);
    state.add_regeneration_shield(attacker);

    assert!(!state.destroy(attacker));

    let combat = state.combat.as_ref().unwrap();
    assert!(combat.attackers.is_empty());
    assert!(combat.blockers.is_empty());
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();
    assert_eq!(state.get_player(BOB).unwrap().life_total, STARTING_LIFE);
    assert_eq!(state.objects[&blocker].damage_marked, 0);
}

// CR 701.19a: only an attacking or blocking creature is removed from
// combat.
#[test]
fn a_creature_outside_combat_regenerates_without_touching_combat() {
    let mut state = two_player_game();
    let (_, blocker) = blocked_attack(&mut state);
    let bystander = add_creature(&mut state, BOB, 1, 1);
    state.add_regeneration_shield(bystander);

    assert!(!state.destroy(bystander));

    let combat = state.combat.as_ref().unwrap();
    assert_eq!(combat.attackers.len(), 1);
    assert_eq!(combat.blockers[0].object_id, blocker);
    assert!(!combat.blockers[0].removed);
}
