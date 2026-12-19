use mtg_engine::cards::tests_support::{game, graveyard, permanent, ALICE, BOB};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::counter::CounterType;
use mtg_engine::game::effect::living_end::time_counter;
use mtg_engine::game::state::GameState;
use mtg_engine::game::zone::ZoneType;

use crate::conversions::game_state_output;

const ARCHON: &str = "Archon of Cruelty";
const ARCHON_POWER: i32 = 6;
const ONE_COUNTER: u32 = 1;
const TWO_COUNTERS: u32 = 2;

fn archon_with_a_minus_counter(state: &mut GameState) -> ObjectId {
    let archon = permanent(state, ALICE, ARCHON);
    state
        .objects
        .get_mut(&archon)
        .unwrap()
        .add_counters(CounterType::minus_one_minus_one(), ONE_COUNTER);
    archon
}

// CR 122.2, 400.7
#[test]
fn an_exiled_permanent_has_no_counters_and_its_printed_power() {
    let mut state = game();
    let archon = archon_with_a_minus_counter(&mut state);

    state.move_object(archon, ZoneType::Exile);

    assert!(state.objects[&archon].counters.is_empty());
    let view = game_state_output(&state, Some(BOB));
    let exiled = view
        .exile
        .unwrap()
        .into_iter()
        .find(|card| card.object_id == archon as i64)
        .expect("Archon is in exile");
    assert_eq!(exiled.counters, None);
    assert_eq!(exiled.effective_power, Some(ARCHON_POWER));
}

#[test]
fn a_permanent_that_dies_has_no_counters_in_the_graveyard() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    state
        .objects
        .get_mut(&bears)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), TWO_COUNTERS);

    state.move_object(bears, ZoneType::Graveyard);

    assert!(graveyard(&state, BOB).contains(&bears));
    assert!(state.objects[&bears].counters.is_empty());
}

#[test]
fn a_permanent_that_returns_from_exile_comes_back_without_its_counters() {
    let mut state = game();
    let archon = archon_with_a_minus_counter(&mut state);

    state.move_object(archon, ZoneType::Exile);
    state.move_onto_battlefield(archon, &ALICE.to_string());

    assert!(state.battlefield.contains(&archon));
    assert!(state.objects[&archon].counters.is_empty());
}

// CR 608.2h
#[test]
fn the_counters_a_permanent_had_as_it_left_stay_its_last_known_information() {
    let mut state = game();
    let archon = archon_with_a_minus_counter(&mut state);
    let minus = CounterType::minus_one_minus_one();

    state.move_object(archon, ZoneType::Graveyard);

    assert_eq!(state.last_known_counter_count(archon, &minus), ONE_COUNTER);
    state.move_object(archon, ZoneType::Exile);
    assert_eq!(state.last_known_counter_count(archon, &minus), 0);
}

// CR 702.62a: a card exiled with suspend gets its time counters in exile.
#[test]
fn counters_put_on_a_card_in_exile_stay_on_it() {
    let mut state = game();
    let archon = permanent(&mut state, ALICE, ARCHON);
    state.move_object(archon, ZoneType::Exile);
    let time = time_counter();

    state
        .objects
        .get_mut(&archon)
        .unwrap()
        .add_counters(time.clone(), TWO_COUNTERS);

    assert_eq!(state.objects[&archon].counter_count(&time), TWO_COUNTERS);
}
