use super::tests_affinity_support::cast_way;
use super::tests_allosaurus_support::choose_objects;
use super::tests_ponza_support::bob_has_priority;
use super::tests_support::{add_mana, cast, game, in_hand, object, ALICE, BOB};
use crate::engine::actions::cast_spell_with;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const DISRUPTING_SHOAL: &str = "Disrupting Shoal";
const NOURISHING_SHOAL: &str = "Nourishing Shoal";
const TRAINER: &str = "Thundertrap Trainer";
const TITAN: &str = "Primeval Titan";
const BEARS: &str = "Grizzly Bears";
const PITCH: CastWay = CastWay::Alternative(0);
const SHOAL_COLORED: u32 = 2;
const BEARS_MANA: u32 = 2;
const TRAINER_MANA_VALUE: u32 = 2;
const TITAN_MANA_VALUE: u32 = 6;
const CHOSEN_X: u32 = 3;

/// `caster` casts `shoal_name` by exiling `exiled_name` from their hand and
/// returns the Shoal's mana value on the stack.
fn pitch(
    state: &mut GameState,
    caster: &str,
    (shoal_name, exiled_name): (&str, &str),
    targets: Vec<SpellTarget>,
) -> u32 {
    let shoal = in_hand(state, caster, shoal_name);
    let exiled = in_hand(state, caster, exiled_name);
    cast_way(state, caster, shoal, PITCH, targets);
    choose_objects(state, caster, &[exiled]);
    assert!(state.stack.contains(&shoal));
    state.mana_value(shoal)
}

// CR 107.3a, 202.3e: X is the exiled card's mana value while the Shoal is on
// the stack.
#[test]
fn a_disrupting_shoal_cast_by_exiling_a_two_drop_has_mana_value_four_on_the_stack() {
    let mut state = game();
    let bears = in_hand(&mut state, ALICE, BEARS);
    add_mana(&mut state, ALICE, ManaType::Green, BEARS_MANA);
    cast(&mut state, ALICE, bears, vec![]).unwrap();
    bob_has_priority(&mut state);

    let mana_value = pitch(
        &mut state,
        BOB,
        (DISRUPTING_SHOAL, TRAINER),
        vec![object(bears)],
    );

    assert_eq!(mana_value, TRAINER_MANA_VALUE + SHOAL_COLORED);
}

#[test]
fn a_nourishing_shoal_cast_by_exiling_a_six_drop_has_mana_value_eight_on_the_stack() {
    let mut state = game();

    let mana_value = pitch(&mut state, ALICE, (NOURISHING_SHOAL, TITAN), vec![]);

    assert_eq!(mana_value, TITAN_MANA_VALUE + SHOAL_COLORED);
}

#[test]
fn a_nourishing_shoal_cast_for_its_mana_cost_has_the_chosen_x() {
    let mut state = game();
    let shoal = in_hand(&mut state, ALICE, NOURISHING_SHOAL);
    add_mana(&mut state, ALICE, ManaType::Green, CHOSEN_X + SHOAL_COLORED);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: shoal,
            targets: Some(vec![]),
            x: Some(CHOSEN_X),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(state.mana_value(shoal), CHOSEN_X + SHOAL_COLORED);
}

// CR 107.3g, 202.3e: X is 0 in the hand.
#[test]
fn a_shoal_in_the_hand_has_mana_value_two() {
    let mut state = game();
    let shoal = in_hand(&mut state, ALICE, DISRUPTING_SHOAL);

    assert_eq!(state.mana_value(shoal), SHOAL_COLORED);
}
