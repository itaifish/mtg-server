use super::choice::{NOT_A_YES_NO_CHOICE, NOT_YOUR_CHOICE};
use super::legality::NOT_ENOUGH_LIFE;
use super::tests_support::{
    assert_illegal, assert_unimplemented, life, main_phase_game, on_battlefield, with_trigger,
    ALICE, BOB,
};
use super::{play_land, resolve_choice};
use crate::game::card::ObjectId;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::TriggerEvent;
use crate::game::state::tests_helper::add_to_hand;
use crate::game::state::{ChoiceEffect, ChoiceKind, GameState, PendingChoice};

const SHOCK_LAND: &str = "Sacred Foundry";
const SHOCK_LAND_LIFE: i32 = 2;
const STARTING_LIFE: i32 = 20;
const TOO_LITTLE_LIFE: i32 = 1;

fn play_shock_land(state: &mut GameState) -> ObjectId {
    let shock_land = add_to_hand(state, SHOCK_LAND, ALICE);
    play_land(state, ALICE, shock_land).unwrap();
    shock_land
}

fn set_life(state: &mut GameState, player_id: &str, life_total: i32) {
    state.get_player_mut(player_id).unwrap().life_total = life_total;
}

fn choice(kind: ChoiceKind) -> Option<PendingChoice> {
    Some(PendingChoice {
        player_id: ALICE.into(),
        kind,
        prompt: String::new(),
    })
}

#[test]
fn the_prompt_names_the_payment_in_plain_words() {
    let mut state = main_phase_game();
    play_shock_land(&mut state);

    assert_eq!(state.pending_choice.unwrap().prompt, "Pay 2 life?");
}

#[test]
fn paying_life_for_a_land_is_a_loss_of_life() {
    let mut state = main_phase_game();
    let effect = Effect::GainEnergy {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    };
    on_battlefield(
        &mut state,
        BOB,
        with_trigger(TriggerEvent::LifeLost, effect),
    );
    play_shock_land(&mut state);

    resolve_choice(&mut state, ALICE, true).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE - SHOCK_LAND_LIFE);
    assert_eq!(state.stack.len(), 1, "the loss of life triggers abilities");
}

#[test]
fn a_player_with_too_little_life_is_not_offered_the_payment() {
    let mut state = main_phase_game();
    set_life(&mut state, ALICE, TOO_LITTLE_LIFE);

    let shock_land = play_shock_land(&mut state);

    assert!(state.pending_choice.is_none());
    assert!(state.battlefield.contains(&shock_land));
    assert!(state.objects[&shock_land].tapped);
    assert_eq!(state.lands_played_this_turn, 1);
}

#[test]
fn a_payment_the_player_can_no_longer_make_leaves_the_choice_pending() {
    let mut state = main_phase_game();
    let shock_land = play_shock_land(&mut state);
    set_life(&mut state, ALICE, TOO_LITTLE_LIFE);

    assert_illegal(resolve_choice(&mut state, ALICE, true), NOT_ENOUGH_LIFE);

    assert_eq!(life(&state, ALICE), TOO_LITTLE_LIFE);
    assert!(state.pending_choice.is_some());
    assert!(state.is_in_hand(ALICE, shock_land));
}

#[test]
fn a_wrong_kind_of_answer_leaves_the_choice_pending() {
    let mut state = main_phase_game();
    state.pending_choice = choice(ChoiceKind::PickOne { options: vec![] });

    assert_illegal(resolve_choice(&mut state, ALICE, true), NOT_A_YES_NO_CHOICE);

    assert!(state.pending_choice.is_some());
}

#[test]
fn another_player_cannot_answer() {
    let mut state = main_phase_game();
    play_shock_land(&mut state);

    assert_illegal(resolve_choice(&mut state, BOB, true), NOT_YOUR_CHOICE);

    assert!(state.pending_choice.is_some());
}

#[test]
fn a_choice_that_resolves_an_effect_is_unimplemented() {
    let mut state = main_phase_game();
    let effect = Effect::GainLife {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    };
    state.pending_choice = choice(ChoiceKind::YesNo {
        yes: ChoiceEffect::ResolveEffect(effect),
        no: ChoiceEffect::Nothing,
    });

    assert_unimplemented(
        resolve_choice(&mut state, ALICE, true),
        "a choice that resolves an effect",
    );

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert!(state.pending_choice.is_some());
}

#[test]
fn an_answer_counts_as_an_action() {
    let mut state = main_phase_game();
    play_shock_land(&mut state);
    let actions_before = state.action_count;

    resolve_choice(&mut state, ALICE, false).unwrap();

    assert_eq!(state.action_count, actions_before + 1);
}
