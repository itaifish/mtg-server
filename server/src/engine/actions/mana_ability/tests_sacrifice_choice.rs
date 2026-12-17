use super::CHOSEN_CANNOT_PAY;
use crate::cards::tokens;
use crate::engine::actions::ability_cost::NOT_ENOUGH_OBJECTS;
use crate::engine::actions::tests_support::{
    assert_illegal, main_phase_game, on_battlefield, registered, ALICE,
};
use crate::engine::actions::ActionError;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::GameState;
use crate::store::action::GameAction;

const GOOSE: &str = "Gilded Goose";
const FOREST: &str = "Forest";
/// Gilded Goose's "{T}, Sacrifice a Food: Add {G}", after "{1}{G}, {T}:
/// Create a Food token" and the white, blue, black and red mana abilities.
const GOOSE_GREEN_MANA: usize = 5;
const FOREST_MANA: usize = 0;
const FOOD_ABILITY: usize = 0;
const FOOD_MANA: usize = 2;

struct Board {
    state: GameState,
    goose: ObjectId,
    older_food: ObjectId,
    newer_food: ObjectId,
}

fn food(state: &mut GameState) -> ObjectId {
    on_battlefield(state, ALICE, CardDefinition::from(tokens::food()))
}

fn goose_with_two_foods() -> Board {
    let mut state = main_phase_game();
    let goose = on_battlefield(&mut state, ALICE, registered(GOOSE));
    let older_food = food(&mut state);
    let newer_food = food(&mut state);
    Board {
        state,
        goose,
        older_food,
        newer_food,
    }
}

fn tap_goose(
    state: &mut GameState,
    goose: ObjectId,
    chosen_permanent: Option<ObjectId>,
    paying_for: Option<ObjectId>,
) -> Result<(), ActionError> {
    GameAction::ActivateManaAbility {
        object_id: goose,
        ability_index: GOOSE_GREEN_MANA,
        chosen_permanent,
        paying_for,
    }
    .apply(state, ALICE)
}

fn eat(state: &mut GameState, food: ObjectId) -> Result<(), ActionError> {
    GameAction::ActivateAbility {
        object_id: food,
        ability_index: FOOD_ABILITY,
        targets: vec![],
        payment: vec![SymbolPayment {
            paid_with: vec![ManaType::Green; FOOD_MANA],
        }],
        hold_priority: true,
    }
    .apply(state, ALICE)
}

fn on_the_battlefield(state: &GameState, object_id: ObjectId) -> bool {
    state.battlefield.contains(&object_id)
}

#[test]
fn the_goose_sacrifices_the_food_the_player_chose() {
    let mut board = goose_with_two_foods();

    tap_goose(&mut board.state, board.goose, Some(board.newer_food), None).unwrap();

    assert!(on_the_battlefield(&board.state, board.older_food));
    assert!(!on_the_battlefield(&board.state, board.newer_food));
}

#[test]
fn with_no_choice_the_goose_sacrifices_the_oldest_food() {
    let mut board = goose_with_two_foods();

    tap_goose(&mut board.state, board.goose, None, None).unwrap();

    assert!(!on_the_battlefield(&board.state, board.older_food));
    assert!(on_the_battlefield(&board.state, board.newer_food));
}

#[test]
fn with_no_choice_the_goose_sacrifices_a_tapped_food_first() {
    let mut board = goose_with_two_foods();
    board
        .state
        .objects
        .get_mut(&board.newer_food)
        .unwrap()
        .tapped = true;

    tap_goose(&mut board.state, board.goose, None, None).unwrap();

    assert!(on_the_battlefield(&board.state, board.older_food));
    assert!(!on_the_battlefield(&board.state, board.newer_food));
}

#[test]
fn a_chosen_permanent_that_is_not_a_food_is_refused_and_nothing_is_paid() {
    let mut board = goose_with_two_foods();
    let forest = on_battlefield(&mut board.state, ALICE, registered(FOREST));

    let result = tap_goose(&mut board.state, board.goose, Some(forest), None);

    assert_illegal(result, CHOSEN_CANNOT_PAY);
    assert!(on_the_battlefield(&board.state, board.older_food));
    assert!(on_the_battlefield(&board.state, board.newer_food));
    assert!(on_the_battlefield(&board.state, forest));
    assert!(!board.state.objects[&board.goose].tapped);
}

// CR 605.3a, 601.2h: the older Food is activated with mana from the Goose,
// so the Goose sacrifices the other Food and the older one pays its cost.
#[test]
fn with_no_choice_the_goose_spares_the_food_the_mana_is_for() {
    let mut board = goose_with_two_foods();
    let forest = on_battlefield(&mut board.state, ALICE, registered(FOREST));
    let older_food = board.older_food;

    tap_goose(&mut board.state, board.goose, None, Some(older_food)).unwrap();
    GameAction::ActivateManaAbility {
        object_id: forest,
        ability_index: FOREST_MANA,
        chosen_permanent: None,
        paying_for: Some(older_food),
    }
    .apply(&mut board.state, ALICE)
    .unwrap();

    assert!(on_the_battlefield(&board.state, older_food));
    assert!(!on_the_battlefield(&board.state, board.newer_food));

    eat(&mut board.state, older_food).unwrap();

    assert!(!on_the_battlefield(&board.state, older_food));
    assert_eq!(board.state.stack.len(), 1);
}

#[test]
fn the_goose_is_refused_when_the_only_food_is_the_one_the_mana_is_for() {
    let mut state = main_phase_game();
    let goose = on_battlefield(&mut state, ALICE, registered(GOOSE));
    let only_food = food(&mut state);

    let result = tap_goose(&mut state, goose, None, Some(only_food));

    assert_illegal(result, NOT_ENOUGH_OBJECTS);
    assert!(on_the_battlefield(&state, only_food));
    assert!(!state.objects[&goose].tapped);
}

#[test]
fn the_food_the_mana_is_for_cannot_be_the_chosen_permanent() {
    let mut board = goose_with_two_foods();
    let older_food = board.older_food;

    let result = tap_goose(
        &mut board.state,
        board.goose,
        Some(older_food),
        Some(older_food),
    );

    assert_illegal(result, CHOSEN_CANNOT_PAY);
    assert!(on_the_battlefield(&board.state, older_food));
    assert!(on_the_battlefield(&board.state, board.newer_food));
    assert!(!board.state.objects[&board.goose].tapped);
}

#[test]
fn mana_for_an_object_the_goose_cannot_sacrifice_changes_nothing() {
    let mut board = goose_with_two_foods();
    let forest = on_battlefield(&mut board.state, ALICE, registered(FOREST));

    tap_goose(&mut board.state, board.goose, None, Some(forest)).unwrap();

    assert!(!on_the_battlefield(&board.state, board.older_food));
    assert!(on_the_battlefield(&board.state, board.newer_food));
}
