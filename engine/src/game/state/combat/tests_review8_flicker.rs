use super::{AttackTarget, AttackerInfo, BlockerInfo};
use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::tests_support::{ALICE, BOB};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const PLANESWALKER_LOYALTY: u32 = 4;

fn flicker(state: &mut GameState, object_id: ObjectId, controller: &str) {
    state.move_object(object_id, ZoneType::Exile);
    state.move_onto_battlefield(object_id, &controller.to_string());
}

fn attack(state: &mut GameState, attacker: ObjectId, target: AttackTarget) {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    declare_attackers(
        state,
        ALICE,
        vec![AttackerInfo {
            object_id: attacker,
            target,
        }],
    )
    .unwrap();
}

#[test]
fn a_flickered_attacker_deals_no_combat_damage() {
    let mut state = two_player_game();
    let bears = add_creature(&mut state, ALICE, 2, 2);
    attack(&mut state, bears, AttackTarget::Player(BOB.to_string()));

    flicker(&mut state, bears, ALICE);
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();

    assert!(state.combat.as_ref().unwrap().attackers.is_empty());
    assert_eq!(state.get_player(BOB).unwrap().life_total, 20);
}

#[test]
fn a_flickered_blocker_deals_and_takes_no_damage_and_the_attacker_stays_blocked() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack(&mut state, attacker, AttackTarget::Player(BOB.to_string()));
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    declare_blockers(
        &mut state,
        BOB,
        vec![BlockerInfo {
            object_id: blocker,
            blocking: attacker,
            removed: false,
        }],
    )
    .unwrap();

    flicker(&mut state, blocker, BOB);
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();

    let combat = state.combat.as_ref().unwrap();
    assert!(combat.blockers[0].removed);
    assert_eq!(state.get_player(BOB).unwrap().life_total, 20);
    assert_eq!(state.objects[&attacker].damage_marked, 0);
    assert_eq!(state.objects[&blocker].damage_marked, 0);
}

fn add_planeswalker(state: &mut GameState, controller: &str) -> ObjectId {
    let planeswalker = add_object(
        state,
        controller,
        CardDefinition {
            name: "Test Planeswalker".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(PLANESWALKER_LOYALTY),
            ..Default::default()
        },
    );
    state.move_object(planeswalker, ZoneType::Battlefield);
    planeswalker
}

// CR 506.4c
#[test]
fn an_attacker_stays_attacking_and_blocked_when_the_attacked_planeswalker_leaves() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    let planeswalker = add_planeswalker(&mut state, BOB);
    attack(
        &mut state,
        attacker,
        AttackTarget::Planeswalker(planeswalker),
    );
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    declare_blockers(
        &mut state,
        BOB,
        vec![BlockerInfo {
            object_id: blocker,
            blocking: attacker,
            removed: false,
        }],
    )
    .unwrap();

    flicker(&mut state, planeswalker, BOB);
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();

    let combat = state.combat.as_ref().unwrap();
    assert_eq!(combat.attackers.len(), 1);
    assert_eq!(combat.attackers[0].object_id, attacker);
    assert_eq!(combat.blockers.len(), 1);
    assert_eq!(state.get_player(BOB).unwrap().life_total, 20);
    assert_eq!(
        state.objects[&planeswalker].loyalty_counters,
        PLANESWALKER_LOYALTY
    );
    assert_eq!(state.objects[&attacker].damage_marked, 2);
    assert_eq!(state.objects[&blocker].damage_marked, 2);
}
