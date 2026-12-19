use super::tests_affinity_support::paid;
use super::tests_living_end_support::{
    choose_named, resolve_top, start_next_upkeep, yes_or_no, YES,
};
use super::tests_support::{
    add_mana, answer, game, in_graveyard, in_hand, in_library, permanent, player, resolve, ALICE,
    BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::effect::living_end::time_counter;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const SUSPEND: usize = 0;
const TIME_COUNTERS: u32 = 3;

fn time_counters(state: &GameState, card: ObjectId) -> u32 {
    state.objects[&card].counter_count(&time_counter())
}

fn suspend_living_end(state: &mut GameState) -> ObjectId {
    let living_end = in_hand(state, ALICE, "Living End");
    add_mana(state, ALICE, ManaType::Black, 4);
    activate_ability(
        state,
        ALICE,
        living_end,
        SUSPEND,
        vec![],
        &[
            paid(ManaType::Black, 2),
            paid(ManaType::Black, 1),
            paid(ManaType::Black, 1),
        ],
    )
    .unwrap();
    living_end
}

// CR 702.62a: suspending is a special action that doesn't use the stack.
#[test]
fn living_end_is_suspended_with_three_time_counters() {
    let mut state = game();
    let living_end = suspend_living_end(&mut state);

    assert!(state.exile.contains(&living_end));
    assert!(state.stack.is_empty());
    assert_eq!(time_counters(&state, living_end), TIME_COUNTERS);
}

// CR 202.1b: a card with no mana cost can't be cast for it.
#[test]
fn living_end_cannot_be_cast_from_the_hand() {
    let mut state = game();
    let living_end = in_hand(&mut state, ALICE, "Living End");
    let cast = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: living_end,
            targets: Some(vec![]),
            ..Default::default()
        },
    );
    assert!(matches!(cast, Err(ActionError::Illegal(_))), "{cast:?}");
}

#[test]
fn each_upkeep_removes_a_time_counter_and_the_last_casts_living_end() {
    let mut state = game();
    let living_end = suspend_living_end(&mut state);
    let returned = in_graveyard(&mut state, ALICE, "Striped Riverwinder");
    let sacrificed = permanent(&mut state, BOB, "Grizzly Bears");

    for remaining in (0..TIME_COUNTERS).rev() {
        start_next_upkeep(&mut state);
        resolve_top(&mut state);
        assert_eq!(time_counters(&state, living_end), remaining);
    }
    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);
    assert!(state.stack.contains(&living_end));
    resolve(&mut state);

    assert!(state.battlefield.contains(&returned));
    assert!(!state.battlefield.contains(&sacrificed));
}

#[test]
fn inevitable_betrayal_puts_the_chosen_creature_from_the_opponents_library_into_play() {
    let mut state = game();
    let betrayal = in_hand(&mut state, ALICE, "Inevitable Betrayal");
    let bob_library = in_library(&mut state, BOB, &["Grizzly Bears", "Island"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 3);
    activate_ability(
        &mut state,
        ALICE,
        betrayal,
        SUSPEND,
        vec![],
        &[
            paid(ManaType::Blue, 1),
            paid(ManaType::Blue, 1),
            paid(ManaType::Blue, 1),
        ],
    )
    .unwrap();
    state
        .objects
        .get_mut(&betrayal)
        .unwrap()
        .remove_counters(&time_counter(), TIME_COUNTERS - 1);

    start_next_upkeep(&mut state);
    resolve_top(&mut state);
    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![player(BOB)]),
        );
    }
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Grizzly Bears");

    assert!(state.battlefield.contains(&bob_library[0]));
    assert_eq!(state.objects[&bob_library[0]].controller(), ALICE);
    assert_eq!(state.player_zones[BOB].library, vec![bob_library[1]]);
}
