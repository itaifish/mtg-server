use super::tests_affinity_support::plus_one_counters;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    game, hand, in_hand, in_library, object, permanent, tokens_named, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, check_state_and_triggers};
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::GameState;

const THEORIST: &str = "The Theorist, Jace Beleren";
const PLUS: usize = 0;
const MINUS: usize = 1;
const ULTIMATE: usize = 2;
const STARTING_LOYALTY: u32 = 3;
const ULTIMATE_LOYALTY: u32 = 6;
const BOB_INDEX: usize = 1;
const ALICE_INDEX: usize = 0;
/// A turn after the first, so the active player draws in the draw step.
const LATER_TURN: u32 = 3;

fn loyalty(state: &GameState, planeswalker: ObjectId) -> u32 {
    state.objects[&planeswalker].total_loyalty()
}

fn set_loyalty(state: &mut GameState, planeswalker: ObjectId, loyalty: u32) {
    let card = state.objects.get_mut(&planeswalker).unwrap();
    card.add_counters(CounterType::Loyalty, loyalty - card.total_loyalty());
}

/// Starts the draw step of the player at `active` and puts its triggers on
/// the stack.
fn start_draw_step(state: &mut GameState, active: usize) {
    state.active_player_index = active;
    state.priority_index = active;
    state.phase = Phase::Beginning(BeginningStep::Upkeep);
    state.advance_phase();
    check_state_and_triggers(state);
}

#[test]
fn the_theorist_makes_an_illusion_for_plus_one() {
    let mut state = game();
    let theorist = permanent(&mut state, ALICE, THEORIST);
    assert_eq!(loyalty(&state, theorist), STARTING_LOYALTY);
    activate_ability(&mut state, ALICE, theorist, PLUS, vec![], &[]).unwrap();
    settle(&mut state);
    assert_eq!(loyalty(&state, theorist), STARTING_LOYALTY + 1);
    let illusions = tokens_named(&state, "Illusion");
    assert_eq!(illusions.len(), 1);
    assert_eq!(state.objects[&illusions[0]].controller(), ALICE);
}

#[test]
fn the_theorist_returns_an_opponents_creature_for_minus_two() {
    let mut state = game();
    let theorist = permanent(&mut state, ALICE, THEORIST);
    let frog = permanent(&mut state, BOB, "Psychic Frog");
    activate_ability(&mut state, ALICE, theorist, MINUS, vec![object(frog)], &[]).unwrap();
    settle(&mut state);
    assert!(hand(&state, BOB).contains(&frog));
    assert_eq!(loyalty(&state, theorist), STARTING_LOYALTY - 2);
}

#[test]
fn the_theorist_cannot_return_a_creature_of_its_controller() {
    let mut state = game();
    let theorist = permanent(&mut state, ALICE, THEORIST);
    let frog = permanent(&mut state, ALICE, "Psychic Frog");
    let activation = activate_ability(&mut state, ALICE, theorist, MINUS, vec![object(frog)], &[]);
    assert!(activation.is_err());
}

#[test]
fn the_theorist_may_use_minus_two_with_no_target() {
    let mut state = game();
    let theorist = permanent(&mut state, ALICE, THEORIST);
    activate_ability(&mut state, ALICE, theorist, MINUS, vec![], &[]).unwrap();
    settle(&mut state);
    assert_eq!(loyalty(&state, theorist), STARTING_LOYALTY - 2);
}

#[test]
fn the_theorist_ultimate_draws_three_then_grows_each_creature_by_the_hand_size() {
    let mut state = game();
    let theorist = permanent(&mut state, ALICE, THEORIST);
    set_loyalty(&mut state, theorist, ULTIMATE_LOYALTY);
    let frog = permanent(&mut state, ALICE, "Psychic Frog");
    let theirs = permanent(&mut state, BOB, "Psychic Frog");
    in_hand(&mut state, ALICE, "Island");
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains"]);
    activate_ability(&mut state, ALICE, theorist, ULTIMATE, vec![], &[]).unwrap();
    settle(&mut state);
    let hand_size = 4;
    assert_eq!(hand(&state, ALICE).len(), hand_size);
    assert_eq!(plus_one_counters(&state, frog), 4);
    assert_eq!(plus_one_counters(&state, theirs), 0);
}

#[test]
fn the_theorist_draws_a_card_in_each_opponents_draw_step_only() {
    let mut state = game();
    permanent(&mut state, ALICE, THEORIST);
    let mine = in_library(&mut state, ALICE, &["Plains", "Plains"]);
    in_library(&mut state, BOB, &["Mountain", "Mountain"]);

    start_draw_step(&mut state, BOB_INDEX);
    settle(&mut state);
    assert!(hand(&state, ALICE).contains(&mine[1]));
    assert_eq!(hand(&state, ALICE).len(), 1);

    state.turn_number = LATER_TURN;
    start_draw_step(&mut state, ALICE_INDEX);
    settle(&mut state);
    assert_eq!(hand(&state, ALICE).len(), 2);
    assert!(state.player_zones[ALICE].library.is_empty());
}
