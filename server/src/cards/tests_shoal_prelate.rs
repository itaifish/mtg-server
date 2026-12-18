use super::tests_support::{game, in_hand, permanent, ALICE, BOB};
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::continuous::chosen_number_counter;
use crate::game::state::GameState;

const NOURISHING_SHOAL: &str = "Nourishing Shoal";
const BEARS: &str = "Grizzly Bears";
const PRELATE: &str = "Sanctum Prelate";
const PITCH: CastWay = CastWay::Alternative(0);
const BEARS_MANA_VALUE: u32 = 2;
/// CR 202.3e: {X}{G}{G} with X equal to the exiled card's mana value.
const PITCHED_SHOAL_MANA_VALUE: u32 = BEARS_MANA_VALUE + 2;

fn prelate_naming(state: &mut GameState, number: u32) {
    let prelate = permanent(state, BOB, PRELATE);
    state
        .objects
        .get_mut(&prelate)
        .unwrap()
        .add_counters(chosen_number_counter(number), 1);
}

fn pitch_shoal_exiling_bears(state: &mut GameState) -> Result<(), ActionError> {
    let shoal = in_hand(state, ALICE, NOURISHING_SHOAL);
    let bears = in_hand(state, ALICE, BEARS);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: shoal,
            targets: Some(vec![]),
            way: Some(PITCH),
            cost_objects: Some(vec![bears]),
            ..Default::default()
        },
    )
    .map(|_| assert!(state.stack.contains(&shoal)))
}

// CR 107.3a, 202.3e: a Shoal pitched with a two-drop has mana value four as
// it is cast, so Sanctum Prelate naming four stops it.
#[test]
fn sanctum_prelate_naming_four_stops_a_shoal_pitching_a_two_drop() {
    let mut state = game();
    prelate_naming(&mut state, PITCHED_SHOAL_MANA_VALUE);

    let cast = pitch_shoal_exiling_bears(&mut state);

    assert!(matches!(cast, Err(ActionError::Illegal(_))), "{cast:?}");
    assert!(state.stack.is_empty());
}

#[test]
fn sanctum_prelate_naming_two_allows_a_shoal_pitching_a_two_drop() {
    let mut state = game();
    prelate_naming(&mut state, BEARS_MANA_VALUE);

    pitch_shoal_exiling_bears(&mut state).unwrap();
}
