use super::etb::{enter_battlefield, enter_battlefield_resuming_tapped, Entry};
use super::tests_support::{
    creature, in_hand, land, main_phase_game, with_entry_modification, ALICE,
};
use super::{resolve_choice, ActionError};
use crate::game::counter::CounterType;
use crate::game::effect::Condition;
use crate::game::event::EventModification;
use crate::game::state::DecisionAnswer;
use crate::game::zone::ZoneType;

const COUNTERS: u32 = 2;
const LIFE_NEVER_REACHED: u32 = 100;

#[test]
fn a_permanent_enters_with_its_counters() {
    let mut state = main_phase_game();
    let modification = EventModification::EntersWith {
        counter: CounterType::plus_one_plus_one(),
        count: COUNTERS,
    };
    let id = in_hand(
        &mut state,
        ALICE,
        with_entry_modification(creature(1, 1), modification),
    );

    assert_eq!(enter_battlefield(&mut state, id).unwrap(), Entry::Entered);

    let card = &state.objects[&id];
    assert_eq!(
        card.counter_count(&CounterType::plus_one_plus_one()),
        COUNTERS
    );
}

#[test]
fn a_permanent_enters_tapped_unless_its_condition_holds() {
    let mut state = main_phase_game();
    let modification =
        EventModification::EntersTappedUnless(Condition::LifeAtOrAbove(LIFE_NEVER_REACHED));
    let id = in_hand(
        &mut state,
        ALICE,
        with_entry_modification(land(), modification),
    );

    enter_battlefield(&mut state, id).unwrap();

    assert!(state.objects[&id].tapped);
}

#[test]
fn a_permanent_keeps_nothing_from_an_earlier_time_on_the_battlefield() {
    let mut state = main_phase_game();
    let id = in_hand(&mut state, ALICE, creature(2, 2));
    let card = state.objects.get_mut(&id).unwrap();
    card.tapped = true;
    card.summoning_sick = false;
    card.damage_marked = 1;
    card.add_counters(CounterType::plus_one_plus_one(), COUNTERS);

    enter_battlefield(&mut state, id).unwrap();

    let card = &state.objects[&id];
    assert!(!card.tapped);
    assert!(card.summoning_sick);
    assert_eq!(card.damage_marked, 0);
    assert!(card.counters.is_empty());
}

#[test]
fn a_tapped_entry_stays_tapped_when_it_waits_on_a_choice() {
    let mut state = main_phase_game();
    let id = in_hand(
        &mut state,
        ALICE,
        with_entry_modification(creature(1, 1), EventModification::ChooseNumber),
    );

    assert_eq!(
        enter_battlefield_resuming_tapped(&mut state, id, None).unwrap(),
        Entry::AwaitsChoice
    );
    resolve_choice(&mut state, ALICE, DecisionAnswer::Number(3)).unwrap();

    assert!(state.battlefield.contains(&id));
    assert!(state.objects[&id].tapped);
}

#[test]
fn an_unsupported_replacement_is_an_error_and_the_object_stays() {
    let mut state = main_phase_game();
    let modification = EventModification::RedirectToZone(ZoneType::Exile);
    let id = in_hand(
        &mut state,
        ALICE,
        with_entry_modification(creature(1, 1), modification),
    );

    let result = enter_battlefield(&mut state, id);

    assert!(matches!(result, Err(ActionError::Unimplemented(_))));
    assert!(state.is_in_hand(ALICE, id));
}
