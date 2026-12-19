use mtg_engine::cards::card_by_name;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::stack::StackEntry;
use mtg_engine::game::state::tests_helper::{add_object, add_to_hand, two_player_game};
use mtg_engine::game::state::GameState;

use super::game_state_output;
use super::tests_support::{add_permanent, ALICE};

/// Its power and toughness are the domain count of its controller.
const DOMAIN_CREATURE: &str = "Territorial Kavu";
/// A land with the Mountain and Plains types.
const TWO_TYPE_LAND: &str = "Sacred Foundry";
const BEARS: &str = "Grizzly Bears";
const INSTANT: &str = "Lightning Bolt";
const TWO_TYPES: (Option<i32>, Option<i32>) = (Some(2), Some(2));
const BEARS_SIZE: (Option<i32>, Option<i32>) = (Some(2), Some(2));
const NO_SIZE: (Option<i32>, Option<i32>) = (None, None);

fn game_with_two_land_types() -> GameState {
    let mut state = two_player_game();
    add_permanent(&mut state, ALICE, TWO_TYPE_LAND);
    state
}

fn new_card(state: &mut GameState, name: &str) -> ObjectId {
    add_object(state, ALICE, card_by_name(name).unwrap().clone())
}

fn hand_size_of(state: &GameState, object_id: ObjectId) -> (Option<i32>, Option<i32>) {
    game_state_output(state, Some(ALICE))
        .hand
        .unwrap()
        .into_iter()
        .find(|card| card.object_id == object_id as i64)
        .map(|card| (card.effective_power, card.effective_toughness))
        .unwrap()
}

// CR 604.3: the ability that defines the power and toughness works in the
// hand, so the card is not shown with the 0/0 printed for its stars.
#[test]
fn a_card_in_the_hand_is_shown_with_the_size_its_ability_defines() {
    let mut state = game_with_two_land_types();
    let kavu = add_to_hand(&mut state, DOMAIN_CREATURE, ALICE);

    assert_eq!(hand_size_of(&state, kavu), TWO_TYPES);
}

#[test]
fn a_creature_card_in_the_hand_is_shown_with_its_printed_size() {
    let mut state = two_player_game();
    let bears = add_to_hand(&mut state, BEARS, ALICE);

    assert_eq!(hand_size_of(&state, bears), BEARS_SIZE);
}

#[test]
fn a_card_with_no_power_or_toughness_is_shown_with_no_size() {
    let mut state = two_player_game();
    let instant = add_to_hand(&mut state, INSTANT, ALICE);

    assert_eq!(hand_size_of(&state, instant), NO_SIZE);
}

// CR 604.3
#[test]
fn a_card_in_a_graveyard_is_shown_with_the_size_its_ability_defines() {
    let mut state = game_with_two_land_types();
    let kavu = new_card(&mut state, DOMAIN_CREATURE);
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .graveyard
        .push(kavu);

    let shown = game_state_output(&state, None)
        .graveyards
        .unwrap()
        .into_iter()
        .flat_map(|entry| entry.cards)
        .find(|card| card.object_id == kavu as i64)
        .unwrap();

    assert_eq!(
        (shown.effective_power, shown.effective_toughness),
        TWO_TYPES
    );
}

// CR 604.3
#[test]
fn a_spell_on_the_stack_is_shown_with_the_size_its_ability_defines() {
    let mut state = game_with_two_land_types();
    let kavu = new_card(&mut state, DOMAIN_CREATURE);
    state.stack.push(StackEntry::spell(kavu, ALICE, vec![], 0));
    let instant = new_card(&mut state, INSTANT);
    state
        .stack
        .push(StackEntry::spell(instant, ALICE, vec![], 0));

    let sizes: Vec<(Option<i32>, Option<i32>)> = game_state_output(&state, None)
        .stack
        .unwrap()
        .into_iter()
        .map(|entry| (entry.effective_power, entry.effective_toughness))
        .collect();

    assert_eq!(sizes, [TWO_TYPES, NO_SIZE]);
}
