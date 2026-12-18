use super::tests_allosaurus_support::offered;
use super::tests_ponza_support::bob_has_priority;
use super::tests_support::{add_mana, cast, game, in_hand, object, resolve, ALICE, BOB};
use crate::engine::actions::cast::NO_CARD_WITH_MANA_VALUE_X;
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const DISRUPTING_SHOAL: &str = "Disrupting Shoal";
const BEARS: &str = "Grizzly Bears";
const SPELL_SNARE: &str = "Spell Snare";
const TRAINER: &str = "Thundertrap Trainer";
const PITCH: CastWay = CastWay::Alternative(0);
const BEARS_MANA: u32 = 2;
const SNARE_MANA_VALUE: u32 = 1;
const TRAINER_MANA_VALUE: u32 = 2;
const NO_BLUE_CARD_HAS_IT: u32 = 3;

struct Table {
    bears: ObjectId,
    shoal: ObjectId,
    snare: ObjectId,
    trainer: ObjectId,
}

/// Alice casts Grizzly Bears, and Bob holds Disrupting Shoal, Spell Snare
/// (mana value one) and Thundertrap Trainer (mana value two) with priority.
fn bears_on_the_stack(state: &mut GameState) -> Table {
    let bears = in_hand(state, ALICE, BEARS);
    add_mana(state, ALICE, ManaType::Green, BEARS_MANA);
    cast(state, ALICE, bears, vec![]).unwrap();
    bob_has_priority(state);
    Table {
        bears,
        shoal: in_hand(state, BOB, DISRUPTING_SHOAL),
        snare: in_hand(state, BOB, SPELL_SNARE),
        trainer: in_hand(state, BOB, TRAINER),
    }
}

fn pitch(
    state: &mut GameState,
    table: &Table,
    x: u32,
    exiled: Option<ObjectId>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        BOB,
        CastRequest {
            object_id: table.shoal,
            targets: Some(vec![object(table.bears)]),
            way: Some(PITCH),
            x: Some(x),
            cost_objects: exiled.map(|card| vec![card]),
            ..Default::default()
        },
    )
    .map(|_| ())
}

// CR 107.3a: the exiled card's mana value must equal the announced X.
#[test]
fn a_shoal_with_x_one_offers_only_the_blue_cards_with_mana_value_one() {
    let mut state = game();
    let table = bears_on_the_stack(&mut state);

    pitch(&mut state, &table, SNARE_MANA_VALUE, None).unwrap();

    assert_eq!(offered(&state), vec![table.snare]);
}

#[test]
fn a_shoal_with_x_one_refuses_a_two_drop_for_the_cost() {
    let mut state = game();
    let table = bears_on_the_stack(&mut state);

    let cast = pitch(&mut state, &table, SNARE_MANA_VALUE, Some(table.trainer));

    assert!(matches!(cast, Err(ActionError::Illegal(_))), "{cast:?}");
    assert!(!state.stack.contains(&table.shoal));
}

#[test]
fn a_shoal_with_an_x_no_blue_card_has_is_refused_with_the_reason() {
    let mut state = game();
    let table = bears_on_the_stack(&mut state);

    let cast = pitch(&mut state, &table, NO_BLUE_CARD_HAS_IT, None);

    assert!(
        matches!(&cast, Err(ActionError::Illegal(reason)) if reason == NO_CARD_WITH_MANA_VALUE_X),
        "{cast:?}"
    );
    assert!(state.pending_decision.is_none());
}

#[test]
fn a_shoal_with_x_two_exiling_a_two_drop_counters_the_two_drop() {
    let mut state = game();
    let table = bears_on_the_stack(&mut state);

    pitch(&mut state, &table, TRAINER_MANA_VALUE, Some(table.trainer)).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.exile.contains(&table.trainer));
    assert!(!state.battlefield.contains(&table.bears));
    assert!(state.stack.is_empty());
}
