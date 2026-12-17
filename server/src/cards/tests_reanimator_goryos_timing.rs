//! Goryo's Vengeance cast in an end step, and its splice targets when the
//! cast names none.

use super::tests_control_support::{choose_objects, legal_objects};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, cast, game, go_to_end_step, in_graveyard, in_hand, in_library, object, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, pass_priority};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::state::GameState;

const GORYOS: &str = "Goryo's Vengeance";
const END_STEP: Phase = Phase::Ending(EndingStep::End);
const BOB_DRAW: &str = "Plains";
const GORYOS_MANA: u32 = 2;
const SPLICED_GORYOS_MANA: u32 = 5;
const SPELL_TARGET_PROMPT: &str = "Choose a target for the spell";
const SPLICE_TARGET_PROMPT: &str = "Choose a target for the spliced card";

fn on_battlefield(state: &GameState, object_id: ObjectId) -> bool {
    state.battlefield.contains(&object_id)
}

/// Passes priority, and resolves what goes on the stack, until `done`.
fn pass_until(state: &mut GameState, done: impl Fn(&GameState) -> bool) {
    while !done(state) {
        let player_id = state.priority_player().id.clone();
        pass_priority(state, &player_id).unwrap();
        settle(state);
    }
}

fn prompt(state: &GameState) -> &str {
    &state.pending_decision.as_ref().expect("a decision").prompt
}

/// CR 603.7: "at the beginning of the next end step" waits for an end step
/// that begins after the spell resolves, so a cast during the end step
/// keeps the creature until the end step of the next turn.
#[test]
fn goryos_vengeance_cast_in_the_end_step_exiles_at_the_next_end_step() {
    let mut state = game();
    let griselbrand = in_graveyard(&mut state, ALICE, "Griselbrand");
    let goryos = in_hand(&mut state, ALICE, GORYOS);
    in_library(&mut state, BOB, &[BOB_DRAW]);
    go_to_end_step(&mut state);
    add_mana(&mut state, ALICE, ManaType::Black, GORYOS_MANA);
    cast(&mut state, ALICE, goryos, vec![object(griselbrand)]).unwrap();
    settle(&mut state);
    assert!(on_battlefield(&state, griselbrand));

    pass_until(&mut state, |state| state.active_player().id != ALICE);
    assert!(on_battlefield(&state, griselbrand));

    pass_until(&mut state, |state| state.phase == END_STEP);
    settle(&mut state);
    assert!(state.exile.contains(&griselbrand));
}

/// CR 601.2c, 702.47b: a cast that sends no targets is asked for the
/// spell's target first, then for the spliced card's target.
#[test]
fn a_spliced_cast_with_no_targets_asks_for_the_spells_target_first() {
    let mut state = game();
    let griselbrand = in_graveyard(&mut state, ALICE, "Griselbrand");
    let atraxa = in_graveyard(&mut state, ALICE, "Atraxa, Grand Unifier");
    let goryos = in_hand(&mut state, ALICE, GORYOS);
    let spliced = in_hand(&mut state, ALICE, GORYOS);
    add_mana(&mut state, ALICE, ManaType::Black, SPLICED_GORYOS_MANA);
    let request = CastRequest {
        object_id: goryos,
        ..Default::default()
    };
    cast_spell_with(&mut state, ALICE, request).unwrap();
    assert_eq!(legal_objects(&state), vec![spliced]);
    choose_objects(&mut state, ALICE, &[spliced]);

    assert_eq!(prompt(&state), SPELL_TARGET_PROMPT);
    choose_objects(&mut state, ALICE, &[griselbrand]);
    assert_eq!(prompt(&state), SPLICE_TARGET_PROMPT);
    choose_objects(&mut state, ALICE, &[atraxa]);
    settle(&mut state);

    assert!(on_battlefield(&state, griselbrand));
    assert!(on_battlefield(&state, atraxa));
}
