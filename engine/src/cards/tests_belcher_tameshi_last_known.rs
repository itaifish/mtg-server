use super::tests_affinity_support::resolve_all;
use super::tests_belcher_support::{BEARS, SPECIMEN, TAMESHI};
use super::tests_living_end_support::{yes_or_no, YES};
use super::tests_support::{game, hand, in_hand, in_library, permanent, ALICE};
use crate::engine::actions::{check_state_and_triggers, play_land};
use crate::game::card::ObjectId;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

fn return_to_hand(state: &mut GameState, object_id: ObjectId) {
    state.move_object(object_id, ZoneType::Hand);
    check_state_and_triggers(state);
    resolve_all(state);
}

fn play_laboratory(state: &mut GameState, specimen: ObjectId) {
    play_land(state, ALICE, specimen).unwrap();
    yes_or_no(state, ALICE, YES);
    check_state_and_triggers(state);
}

// CR 603.10a: the land face is a noncreature permanent as it leaves, though
// the same card left the battlefield as a creature earlier in the turn.
#[test]
fn tameshi_draws_for_a_land_face_whose_card_left_as_a_creature_earlier() {
    let mut state = game();
    permanent(&mut state, ALICE, TAMESHI);
    let drawn = in_library(&mut state, ALICE, &[BEARS])[0];
    let specimen = permanent(&mut state, ALICE, SPECIMEN);

    return_to_hand(&mut state, specimen);
    assert!(!hand(&state, ALICE).contains(&drawn));
    play_laboratory(&mut state, specimen);
    return_to_hand(&mut state, specimen);

    assert!(hand(&state, ALICE).contains(&drawn));
}

// CR 603.10a: the creature face is a creature as it leaves, though the same
// card left the battlefield as a land earlier in the turn.
#[test]
fn tameshi_does_not_draw_for_a_creature_whose_card_left_as_a_land_earlier() {
    let mut state = game();
    let drawn = in_library(&mut state, ALICE, &[BEARS])[0];
    let specimen = in_hand(&mut state, ALICE, SPECIMEN);
    play_laboratory(&mut state, specimen);
    return_to_hand(&mut state, specimen);
    permanent(&mut state, ALICE, TAMESHI);

    state.move_object(specimen, ZoneType::Battlefield);
    check_state_and_triggers(&mut state);
    return_to_hand(&mut state, specimen);

    assert!(!hand(&state, ALICE).contains(&drawn));
}
