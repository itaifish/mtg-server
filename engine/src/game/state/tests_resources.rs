use super::player::STARTING_LIFE_TOTAL;
use super::tests_helper::{add_watcher, triggers_from, two_player_game};
use super::GameState;
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const UNKNOWN_PLAYER: &str = "carol";
const AMOUNT: u32 = 2;

fn life_of(state: &GameState, player_id: &str) -> i32 {
    state.get_player(player_id).unwrap().life_total
}

#[test]
fn lose_life_lowers_the_total_and_emits_life_lost() {
    let mut state = two_player_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::LifeLost,
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::Opponent)],
    );

    state.lose_life(BOB, AMOUNT);

    assert_eq!(life_of(&state, BOB), STARTING_LIFE_TOTAL - AMOUNT as i32);
    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn gain_life_raises_the_total_and_emits_life_gained() {
    let mut state = two_player_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::LifeGained,
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
    );

    state.gain_life(ALICE, AMOUNT);

    assert_eq!(life_of(&state, ALICE), STARTING_LIFE_TOTAL + AMOUNT as i32);
    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn a_change_of_zero_life_emits_no_event() {
    let mut state = two_player_game();
    add_watcher(&mut state, ALICE, TriggerEvent::LifeLost, vec![]);
    add_watcher(&mut state, ALICE, TriggerEvent::LifeGained, vec![]);

    state.lose_life(BOB, 0);
    state.gain_life(BOB, 0);

    assert_eq!(life_of(&state, BOB), STARTING_LIFE_TOTAL);
    assert!(state.pending_triggers.is_empty());
}

#[test]
fn a_life_change_for_an_unknown_player_emits_no_event() {
    let mut state = two_player_game();
    add_watcher(&mut state, ALICE, TriggerEvent::LifeLost, vec![]);
    add_watcher(&mut state, ALICE, TriggerEvent::LifeGained, vec![]);

    state.lose_life(UNKNOWN_PLAYER, AMOUNT);
    state.gain_life(UNKNOWN_PLAYER, AMOUNT);

    assert!(state.pending_triggers.is_empty());
}

#[test]
fn a_player_can_pay_life_up_to_their_life_total() {
    let state = two_player_game();

    assert!(state.can_pay_life(ALICE, STARTING_LIFE_TOTAL as u32));
    assert!(!state.can_pay_life(ALICE, STARTING_LIFE_TOTAL as u32 + 1));
}

#[test]
fn a_player_can_always_pay_zero_life() {
    let mut state = two_player_game();
    state.get_player_mut(ALICE).unwrap().life_total = -1;

    assert!(state.can_pay_life(ALICE, 0));
    assert!(!state.can_pay_life(ALICE, 1));
}

#[test]
fn an_unknown_player_cannot_pay_life() {
    let state = two_player_game();

    assert!(!state.can_pay_life(UNKNOWN_PLAYER, 0));
}

#[test]
fn pay_life_loses_the_life_and_emits_life_lost() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, BOB, TriggerEvent::LifeLost, vec![]);

    assert!(state.pay_life(ALICE, AMOUNT));

    assert_eq!(life_of(&state, ALICE), STARTING_LIFE_TOTAL - AMOUNT as i32);
    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn pay_life_changes_nothing_when_the_player_cannot_pay() {
    let mut state = two_player_game();
    state.get_player_mut(ALICE).unwrap().life_total = 1;
    add_watcher(&mut state, BOB, TriggerEvent::LifeLost, vec![]);

    assert!(!state.pay_life(ALICE, AMOUNT));

    assert_eq!(life_of(&state, ALICE), 1);
    assert!(state.pending_triggers.is_empty());
}
