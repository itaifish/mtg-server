use mtg_engine::cards::tests_grixis_support::{settle, ARCHON, BEARS};
use mtg_engine::cards::tests_support::{
    answer, attack_bob, game, graveyard, object, permanent, ALICE, BOB,
};
use mtg_engine::engine::actions::resolve_choice;
use mtg_engine::game::counter::CounterType;
use mtg_engine::game::state::{DecisionAnswer, DecisionKind, GameState};

use crate::conversions::{game_state_output, pending_decision_info};
use mtg_server_sdk::model as api;

const BEARS_POWER: i32 = 2;

fn attack_into_two_bears() -> (GameState, [u64; 2]) {
    let mut state = game();
    let archon = permanent(&mut state, ALICE, ARCHON);
    let untapped = permanent(&mut state, BOB, BEARS);
    let tapped = permanent(&mut state, BOB, BEARS);
    let card = state.objects.get_mut(&tapped).unwrap();
    card.tapped = true;
    card.add_counters(CounterType::plus_one_plus_one(), 1);
    attack_bob(&mut state, &[archon]);
    settle(&mut state);
    (state, [untapped, tapped])
}

#[test]
fn archon_asks_for_one_of_two_same_named_permanents_by_object() {
    let (state, bears) = attack_into_two_bears();

    let decision = state.pending_decision.as_ref().expect("a choice");
    assert_eq!(decision.player_id, BOB);
    let DecisionKind::ChooseObjects {
        min, max, legal, ..
    } = &decision.kind
    else {
        panic!("expected a choice of objects, got {:?}", decision.kind);
    };
    assert_eq!((*min, *max), (1, 1));
    assert_eq!(legal, &vec![object(bears[0]), object(bears[1])]);
}

#[test]
fn the_choice_tells_the_two_permanents_apart_by_id_counters_and_tapped_state() {
    let (state, [untapped, tapped]) = attack_into_two_bears();

    let decision = state.pending_decision.as_ref().unwrap();
    let api::Decision::ChooseObjects(choose) = pending_decision_info(&state, decision).decision
    else {
        panic!("expected a choice of objects");
    };
    let card = |id: u64| {
        choose
            .cards
            .iter()
            .find(|card| card.object_id == id as i64)
            .expect("the card is shown")
    };
    assert_eq!(card(untapped).counters, None);
    assert_eq!(card(tapped).counters.as_ref().map(Vec::len), Some(1));
    assert_eq!(card(untapped).effective_power, Some(BEARS_POWER));
    assert_eq!(card(tapped).effective_power, Some(BEARS_POWER + 1));
    let battlefield = game_state_output(&state, Some(BOB)).battlefield.unwrap();
    let is_tapped = |id: u64| {
        battlefield
            .iter()
            .find(|permanent| permanent.object_id == id as i64)
            .expect("the permanent is shown")
            .tapped
    };
    assert!(!is_tapped(untapped));
    assert!(is_tapped(tapped));
}

#[test]
fn the_player_sacrifices_the_same_named_permanent_they_chose() {
    let (mut state, [untapped, tapped]) = attack_into_two_bears();

    answer(
        &mut state,
        BOB,
        DecisionAnswer::Objects(vec![object(tapped)]),
    );
    settle(&mut state);

    assert!(graveyard(&state, BOB).contains(&tapped));
    assert!(state.battlefield.contains(&untapped));
}

#[test]
fn a_permanent_outside_the_choice_is_refused() {
    let (mut state, _) = attack_into_two_bears();
    let other = permanent(&mut state, BOB, "Island");

    let refused = resolve_choice(
        &mut state,
        BOB,
        DecisionAnswer::Objects(vec![object(other)]),
    );

    assert!(refused.is_err());
    assert!(state.pending_decision.is_some());
}

#[test]
fn the_attacking_player_sees_that_the_defending_player_is_choosing() {
    let (state, _) = attack_into_two_bears();

    let view = game_state_output(&state, Some(ALICE));

    assert!(view.pending_decision.is_none());
    let awaiting = view
        .awaiting_decision
        .expect("the game waits on a decision");
    assert_eq!(awaiting.player_id, BOB);
    assert_eq!(awaiting.kind, api::DecisionKind::ChooseObjects);
}
