use std::collections::BTreeSet;

use super::player::STARTING_LIFE_TOTAL;
use super::tests_helper::{add_creature, add_watcher, triggers_from, two_player_game};
use super::{AttackTarget, AttackerInfo, BlockerInfo, CombatState, GameState};
use crate::game::card::ObjectId;
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};

const ALICE: &str = "alice";
const BOB: &str = "bob";

/// Starts combat in the combat damage step, with every attacker attacking Bob.
fn start_combat(state: &mut GameState, attackers: &[ObjectId], blocks: &[(ObjectId, ObjectId)]) {
    state.combat = Some(CombatState {
        attackers: attackers
            .iter()
            .map(|&object_id| AttackerInfo {
                object_id,
                target: AttackTarget::Player(BOB.into()),
            })
            .collect(),
        blockers: blocks
            .iter()
            .map(|&(object_id, blocking)| BlockerInfo {
                object_id,
                blocking,
            })
            .collect(),
        blockers_declared: true,
        dealt_first_strike: BTreeSet::new(),
    });
    state.phase = Phase::Combat(CombatStep::CombatDamage);
}

fn give_keyword(state: &mut GameState, object_id: ObjectId, keyword: Keyword) {
    state
        .objects
        .get_mut(&object_id)
        .unwrap()
        .keywords
        .insert(keyword, 1);
}

fn deal_first_strike_damage(state: &mut GameState) {
    state.phase = Phase::Combat(CombatStep::FirstStrikeDamage);
    state.deal_combat_damage();
}

fn deal_regular_damage(state: &mut GameState) {
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();
}

fn damage_on(state: &GameState, object_id: ObjectId) -> u32 {
    state.objects[&object_id].damage_marked
}

fn bob_life(state: &GameState) -> i32 {
    state.get_player(BOB).unwrap().life_total
}

#[test]
fn unblocked_attacker_deals_combat_damage_to_the_defending_player() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 3, 3);
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::DamageDealt,
        vec![
            TriggerFilter::IsCombatDamage,
            TriggerFilter::DamageTargetIsPlayer,
        ],
    );
    start_combat(&mut state, &[attacker], &[]);

    state.deal_combat_damage();

    assert_eq!(bob_life(&state), STARTING_LIFE_TOTAL - 3);
    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn attacker_and_blocker_each_emit_a_combat_damage_event() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 3, 3);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::DamageDealt,
        vec![TriggerFilter::IsCombatDamage],
    );
    start_combat(&mut state, &[attacker], &[(blocker, attacker)]);

    state.deal_combat_damage();

    assert_eq!(damage_on(&state, attacker), 2);
    assert_eq!(damage_on(&state, blocker), 3);
    assert_eq!(bob_life(&state), STARTING_LIFE_TOTAL);
    assert_eq!(triggers_from(&state, watcher), 2);
}

#[test]
fn creature_with_no_power_deals_no_combat_damage() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 0, 3);
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::DamageDealt, vec![]);
    start_combat(&mut state, &[attacker], &[]);

    state.deal_combat_damage();

    assert_eq!(bob_life(&state), STARTING_LIFE_TOTAL);
    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn first_striker_deals_damage_in_the_first_strike_step_only() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 5);
    let blocker = add_creature(&mut state, BOB, 1, 5);
    give_keyword(&mut state, attacker, Keyword::FirstStrike);
    start_combat(&mut state, &[attacker], &[(blocker, attacker)]);

    deal_first_strike_damage(&mut state);
    assert_eq!(damage_on(&state, blocker), 2);
    assert_eq!(damage_on(&state, attacker), 0);

    deal_regular_damage(&mut state);
    assert_eq!(damage_on(&state, blocker), 2);
    assert_eq!(damage_on(&state, attacker), 1);
}

#[test]
fn double_striker_deals_damage_in_both_steps() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 5);
    let blocker = add_creature(&mut state, BOB, 1, 5);
    give_keyword(&mut state, blocker, Keyword::DoubleStrike);
    start_combat(&mut state, &[attacker], &[(blocker, attacker)]);

    deal_first_strike_damage(&mut state);
    deal_regular_damage(&mut state);

    assert_eq!(damage_on(&state, attacker), 2);
    assert_eq!(damage_on(&state, blocker), 2);
}

#[test]
fn creature_that_left_the_battlefield_deals_no_combat_damage() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    give_keyword(&mut state, attacker, Keyword::FirstStrike);
    start_combat(&mut state, &[attacker], &[(blocker, attacker)]);

    deal_first_strike_damage(&mut state);
    state.send_to_graveyard(blocker);
    deal_regular_damage(&mut state);

    assert_eq!(damage_on(&state, attacker), 0);
}

#[test]
fn blocked_attacker_deals_no_damage_after_its_blocker_left_the_battlefield() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 3, 3);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    start_combat(&mut state, &[attacker], &[(blocker, attacker)]);
    state.send_to_graveyard(blocker);

    state.deal_combat_damage();

    assert_eq!(bob_life(&state), STARTING_LIFE_TOTAL);
    assert_eq!(damage_on(&state, blocker), 0);
}

#[test]
fn attacker_damages_the_first_blocker_that_is_still_on_the_battlefield() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 3, 3);
    let first_blocker = add_creature(&mut state, BOB, 1, 1);
    let second_blocker = add_creature(&mut state, BOB, 1, 4);
    start_combat(
        &mut state,
        &[attacker],
        &[(first_blocker, attacker), (second_blocker, attacker)],
    );
    state.send_to_graveyard(first_blocker);

    state.deal_combat_damage();

    assert_eq!(damage_on(&state, second_blocker), 3);
    assert_eq!(damage_on(&state, attacker), 1);
}
