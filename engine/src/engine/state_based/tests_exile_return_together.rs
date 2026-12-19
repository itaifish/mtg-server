use crate::engine::actions::tests_support::{
    creature, land, life, main_phase_game, on_battlefield, pass_all, registered,
    with_entry_modification, ALICE, BOB,
};
use crate::engine::actions::{check_state_and_triggers, resolve_choice};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::event::EventModification;
use crate::game::state::tests_helper::add_object;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const PRELATE: &str = "Sanctum Prelate";
const GUIDE: &str = "Guide of Souls";
const CHOSEN_NUMBER: u32 = 1;
const GUIDE_LIFE: i32 = 1;
const PRELATES: i32 = 2;
const POWER: i32 = 2;
const TOUGHNESS: i32 = 2;

fn exiled_until_leaves(state: &mut GameState, definition: CardDefinition) -> (ObjectId, ObjectId) {
    let source = on_battlefield(state, ALICE, land());
    let card = add_object(state, BOB, definition);
    state.exile.insert(card);
    state.link_exile_until_leaves(source, card);
    (source, card)
}

fn end_exiles(state: &mut GameState, sources: &[ObjectId]) {
    for source in sources {
        state.destroy(*source);
    }
    check_state_and_triggers(state);
}

fn asks_bob_for_a_number(state: &GameState) -> bool {
    state.pending_decision.as_ref().is_some_and(|decision| {
        decision.player_id == BOB && matches!(decision.kind, DecisionKind::ChooseNumber { .. })
    })
}

fn resolve_stack(state: &mut GameState) {
    while !state.stack.is_empty() && state.pending_decision.is_none() {
        pass_all(state).unwrap();
    }
}

// CR 610.3d, 603.6a: the Prelate asks for a number before it enters. The
// Guide returns in the same event, so it sees the Prelate enter.
#[test]
fn a_card_returns_together_with_the_card_before_it_that_asked_a_question() {
    let mut state = main_phase_game();
    let (first, prelate) = exiled_until_leaves(&mut state, registered(PRELATE));
    let (second, guide) = exiled_until_leaves(&mut state, registered(GUIDE));
    let life_before = life(&state, BOB);

    end_exiles(&mut state, &[first, second]);

    assert!(asks_bob_for_a_number(&state));
    assert!(state.exile.contains(&prelate) && state.exile.contains(&guide));
    resolve_choice(&mut state, BOB, DecisionAnswer::Number(CHOSEN_NUMBER)).unwrap();

    assert!(state.battlefield.contains(&prelate) && state.battlefield.contains(&guide));
    assert!(state.simultaneous_entry.is_none());
    resolve_stack(&mut state);
    assert_eq!(life(&state, BOB), life_before + GUIDE_LIFE);
}

// CR 610.3d: each card that asks waits for its answer, and the group ends
// after the last card is on the battlefield.
#[test]
fn the_group_stays_open_while_a_second_card_asks_a_question() {
    let mut state = main_phase_game();
    let (first, first_prelate) = exiled_until_leaves(&mut state, registered(PRELATE));
    let (second, second_prelate) = exiled_until_leaves(&mut state, registered(PRELATE));
    let (third, guide) = exiled_until_leaves(&mut state, registered(GUIDE));
    let life_before = life(&state, BOB);

    end_exiles(&mut state, &[first, second, third]);
    resolve_choice(&mut state, BOB, DecisionAnswer::Number(CHOSEN_NUMBER)).unwrap();

    assert!(asks_bob_for_a_number(&state));
    assert!(state.battlefield.contains(&first_prelate));
    assert!(state.exile.contains(&second_prelate) && state.exile.contains(&guide));
    assert!(state.simultaneous_entry.is_some());
    resolve_choice(&mut state, BOB, DecisionAnswer::Number(CHOSEN_NUMBER)).unwrap();

    assert!(state.battlefield.contains(&second_prelate) && state.battlefield.contains(&guide));
    assert!(state.simultaneous_entry.is_none());
    resolve_stack(&mut state);
    assert_eq!(life(&state, BOB), life_before + PRELATES * GUIDE_LIFE);
}

#[test]
fn the_cards_after_one_that_cannot_enter_still_return() {
    let mut state = main_phase_game();
    let stuck = with_entry_modification(creature(POWER, TOUGHNESS), EventModification::Prevent);
    let (first, stays) = exiled_until_leaves(&mut state, stuck);
    let (second, returns) = exiled_until_leaves(&mut state, creature(POWER, TOUGHNESS));

    end_exiles(&mut state, &[first, second]);

    assert!(state.exile.contains(&stays));
    assert!(state.battlefield.contains(&returns));
    assert!(state.simultaneous_entry.is_none());
    assert!(state.pending_decision.is_none());
}
