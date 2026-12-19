use super::tests_deck_tron::{mode_index, payment};
use super::tests_support::{add_mana, answer, game, in_hand, resolve, ALICE};
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::etb::enter_battlefield;
use crate::game::ability::chosen_name_counter;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const FLUTE_COST: u32 = 2;
const NAMED: &str = "Ragavan, Nimble Pilferer";

fn cast_flute(state: &mut GameState) -> ObjectId {
    let flute = in_hand(state, ALICE, "Disruptor Flute");
    add_mana(state, ALICE, ManaType::Colorless, FLUTE_COST);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: flute,
            payment: Some(payment(ManaType::Colorless, FLUTE_COST)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    flute
}

fn has_name(state: &GameState, flute: ObjectId, name: &str) -> bool {
    let counter = chosen_name_counter(name);
    state.objects[&flute]
        .counters
        .iter()
        .any(|entry| entry.counter_type == counter)
}

// CR 614.12: the Flute is not on the battlefield until the name is chosen.
#[test]
fn the_flute_waits_off_the_battlefield_for_the_name() {
    let mut state = game();

    let flute = cast_flute(&mut state);

    assert!(!state.battlefield.contains(&flute));
    assert!(state.pending_triggers.is_empty());
}

#[test]
fn the_flute_enters_with_the_chosen_name() {
    let mut state = game();
    let flute = cast_flute(&mut state);

    let index = mode_index(&state, NAMED);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index]));

    assert!(state.battlefield.contains(&flute));
    assert!(has_name(&state, flute, NAMED));
    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
}

// CR 614.1c: the name is chosen however the Flute enters, not only when it
// is cast.
#[test]
fn a_flute_put_onto_the_battlefield_also_chooses_a_name() {
    let mut state = game();
    let flute = in_hand(&mut state, ALICE, "Disruptor Flute");

    enter_battlefield(&mut state, flute).unwrap();

    assert!(state.pending_decision.is_some());
    assert!(!state.battlefield.contains(&flute));
    let index = mode_index(&state, NAMED);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index]));
    assert!(state.battlefield.contains(&flute));
    assert!(has_name(&state, flute, NAMED));
}
