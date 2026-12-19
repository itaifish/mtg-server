use super::{AttackTarget, AttackerInfo, BlockerInfo, CombatState};
use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::tests_support::{ALICE, BOB};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::event::DamageTarget;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const LOYALTY: u32 = 4;
const STARTING_LIFE: i32 = 20;
const NINJA: ObjectId = 900;
const ONE_INSTANCE: u32 = 1;
/// A combat saved before `removed_targets` was added.
const OLDER_COMBAT: &str = r#"{"attackers":[],"blockers":[],"blockers_declared":false}"#;

fn add_planeswalker(state: &mut GameState, controller: &str) -> ObjectId {
    let planeswalker = add_object(
        state,
        controller,
        CardDefinition {
            name: "Test Planeswalker".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(LOYALTY),
            ..Default::default()
        },
    );
    state.move_object(planeswalker, ZoneType::Battlefield);
    planeswalker
}

fn attack_planeswalker(state: &mut GameState, attacker: ObjectId, planeswalker: ObjectId) {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    declare_attackers(
        state,
        ALICE,
        vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Planeswalker(planeswalker),
        }],
    )
    .unwrap();
}

fn flicker(state: &mut GameState, object_id: ObjectId, controller: &str) {
    state.move_object(object_id, ZoneType::Exile);
    state.move_onto_battlefield(object_id, &controller.to_string());
}

fn deal_damage(state: &mut GameState) {
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();
}

// CR 506.4c: "If it is unblocked, it will deal no combat damage."
#[test]
fn an_unblocked_attacker_deals_no_damage_after_the_attacked_planeswalker_returns() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let planeswalker = add_planeswalker(&mut state, BOB);
    attack_planeswalker(&mut state, attacker, planeswalker);
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    declare_blockers(&mut state, BOB, vec![]).unwrap();

    flicker(&mut state, planeswalker, BOB);
    deal_damage(&mut state);

    let combat = state.combat.as_ref().unwrap();
    assert_eq!(combat.attackers.len(), 1);
    assert!(combat.removed_targets.contains(&planeswalker));
    assert_eq!(state.objects[&planeswalker].loyalty_counters, LOYALTY);
    assert_eq!(state.get_player(BOB).unwrap().life_total, STARTING_LIFE);
}

// CR 506.4c
#[test]
fn an_attacker_stays_attacking_when_the_attacked_planeswalker_dies() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let planeswalker = add_planeswalker(&mut state, BOB);
    attack_planeswalker(&mut state, attacker, planeswalker);

    state.move_object(planeswalker, ZoneType::Graveyard);
    deal_damage(&mut state);

    assert_eq!(state.combat.as_ref().unwrap().attackers.len(), 1);
    assert_eq!(state.get_player(BOB).unwrap().life_total, STARTING_LIFE);
}

// CR 702.19b, 506.4c: the damage beyond lethal has nothing to go to.
#[test]
fn trample_assigns_nothing_to_a_planeswalker_that_left_and_returned() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 5, 5);
    state
        .objects
        .get_mut(&attacker)
        .unwrap()
        .keywords
        .insert(Keyword::Trample, ONE_INSTANCE);
    let blocker = add_creature(&mut state, BOB, 1, 1);
    let planeswalker = add_planeswalker(&mut state, BOB);
    attack_planeswalker(&mut state, attacker, planeswalker);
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
    deal_damage(&mut state);

    assert_eq!(state.objects[&planeswalker].loyalty_counters, LOYALTY);
    assert_eq!(state.get_player(BOB).unwrap().life_total, STARTING_LIFE);
    assert_eq!(state.objects[&blocker].damage_marked, 1);
    assert_eq!(state.objects[&attacker].damage_marked, 1);
}

#[test]
fn a_planeswalker_that_no_creature_attacks_is_not_recorded() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let attacked = add_planeswalker(&mut state, BOB);
    let other = add_planeswalker(&mut state, BOB);
    attack_planeswalker(&mut state, attacker, attacked);

    flicker(&mut state, other, BOB);

    assert!(state.combat.as_ref().unwrap().removed_targets.is_empty());
    assert!(matches!(
        state.attacker_damage_target(&AttackTarget::Planeswalker(attacked)),
        Some(DamageTarget::Object(target)) if target == attacked
    ));
}

// CR 702.49c, 508.4a: a ninja does not enter attacking a planeswalker that
// left the battlefield.
#[test]
fn a_removed_planeswalker_is_no_ninjutsu_target() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let planeswalker = add_planeswalker(&mut state, BOB);
    attack_planeswalker(&mut state, attacker, planeswalker);
    state.return_attacker_for(NINJA, attacker);
    let target = AttackTarget::Planeswalker(planeswalker);
    assert!(state.attack_target_exists(&target));

    flicker(&mut state, planeswalker, BOB);

    assert!(!state.attack_target_exists(&target));
    assert!(state.combat.as_ref().unwrap().ninjutsu_targets.is_empty());
    assert!(!state.enter_attacking_for_ninjutsu(NINJA));
}

#[test]
fn a_combat_saved_without_removed_targets_loads() {
    let combat: CombatState = serde_json::from_str(OLDER_COMBAT).unwrap();

    assert!(combat.removed_targets.is_empty());
}
