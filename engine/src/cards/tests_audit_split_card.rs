use super::spells::CHARGE;
use super::tests_support::{
    add_mana, game, graveyard, in_hand, object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::cast_spell_with;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const TEAR_MODE: u32 = 1;

fn chalice(state: &mut GameState, controller: &str, counters: u32) -> ObjectId {
    let id = permanent(state, controller, "Chalice of the Void");
    state
        .objects
        .get_mut(&id)
        .unwrap()
        .add_counters(CounterType::Named(CHARGE.into()), counters);
    id
}

fn in_zone(state: &GameState, object_id: ObjectId) -> Option<ZoneType> {
    state.find_zone(object_id).map(|(zone, _)| zone)
}

// CR 709.3b: on the stack only the half being cast exists, so Tear has mana
// value 1.
#[test]
fn chalice_at_one_counters_tear_cast_alone() {
    let mut state = game();
    chalice(&mut state, BOB, 1);
    let rest = permanent(&mut state, BOB, "Rest in Peace");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            modes: Some(vec![TEAR_MODE]),
            targets: Some(vec![object(rest)]),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(state.mana_value(wear_tear), 1);
    assert_eq!(
        state.stack.len(),
        2,
        "Chalice must trigger on a 1-mana Tear"
    );
}

// CR 709.3b: Tear alone is not a 3-mana spell.
#[test]
fn chalice_at_three_does_not_counter_tear_cast_alone() {
    let mut state = game();
    chalice(&mut state, BOB, 3);
    let moon = permanent(&mut state, BOB, "Blood Moon");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            modes: Some(vec![TEAR_MODE]),
            targets: Some(vec![object(moon)]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        state.stack.len(),
        1,
        "Chalice at 3 must not trigger on Tear"
    );
    resolve(&mut state);

    assert_eq!(in_zone(&state, moon), Some(ZoneType::Graveyard));
}

// CR 709.3b: Tear, cast as a single half, is a white spell, so Sanctifier en-Vec does not
// exile it as it goes to the graveyard.
#[test]
fn tear_cast_alone_is_white_only() {
    let mut state = game();
    permanent(&mut state, ALICE, "Sanctifier en-Vec");
    let noon = permanent(&mut state, BOB, "High Noon");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            modes: Some(vec![TEAR_MODE]),
            targets: Some(vec![object(noon)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(in_zone(&state, noon), Some(ZoneType::Graveyard));
    assert_eq!(graveyard(&state, ALICE), [wear_tear]);
}
