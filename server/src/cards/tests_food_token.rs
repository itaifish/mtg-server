//! CR 111.10b: Food, "{2}, {T}, Sacrifice this token: You gain 3 life."

use super::tests_support::{
    add_mana, cast, game, in_hand, life, permanent, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::GameState;
use crate::store::action::GameAction;

const GOOSE: &str = "Gilded Goose";
const TEMPLE_GARDEN: &str = "Temple Garden";
const FOOD: &str = "Food";
const FOOD_ABILITY: usize = 0;
const FOOD_MANA: u32 = 2;
const FOOD_LIFE: i32 = 3;
const ALICE_SACRIFICED_FOOD: &str = "Alice sacrificed Food";
const NO_ABILITY_HERE: &str = "no such ability on this object";

/// Alice controls Gilded Goose and the Food token that it made as it
/// entered. The Goose can tap for mana.
fn goose_and_food() -> (GameState, ObjectId, ObjectId) {
    let mut state = game();
    let goose = in_hand(&mut state, ALICE, GOOSE);
    add_mana(&mut state, ALICE, ManaType::Green, 1);
    cast(&mut state, ALICE, goose, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    state.objects.get_mut(&goose).unwrap().summoning_sick = false;
    let food = tokens_named(&state, FOOD)[0];
    (state, goose, food)
}

fn eat(food: ObjectId) -> GameAction {
    GameAction::ActivateAbility {
        object_id: food,
        ability_index: FOOD_ABILITY,
        targets: vec![],
        payment: vec![SymbolPayment {
            paid_with: vec![ManaType::Green; FOOD_MANA as usize],
        }],
        hold_priority: false,
    }
}

/// The index of the legal mana ability of `object_id` that makes
/// `mana_type` now, as the list of actions names it.
fn mana_ability_producing(state: &GameState, object_id: ObjectId, mana_type: ManaType) -> usize {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateManaAbility {
                object_id: id,
                ability_index,
                mana_produced,
                ..
            } if id == object_id
                && mana_produced
                    .iter()
                    .any(|production| production.mana_type == mana_type) =>
            {
                Some(ability_index)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{object_id} has no legal mana ability making {mana_type:?}"))
}

fn offers_food_ability(state: &GameState, food: ObjectId) -> bool {
    for_player(state, ALICE).iter().any(|action| {
        matches!(action, LegalAction::ActivateAbility { object_id, .. } if *object_id == food)
    })
}

fn times_logged(state: &GameState, text: &str) -> usize {
    state
        .event_log
        .entries()
        .filter(|entry| entry.display_text() == text)
        .count()
}

#[test]
fn a_food_token_gains_its_controller_three_life() {
    let (mut state, _, food) = goose_and_food();
    add_mana(&mut state, ALICE, ManaType::Green, FOOD_MANA);
    let before = life(&state, ALICE);

    eat(food).apply(&mut state, ALICE).unwrap();
    GameAction::PassPriority.apply(&mut state, BOB).unwrap();

    assert_eq!(life(&state, ALICE), before + FOOD_LIFE);
    assert!(state.stack.is_empty());
}

// CR 113.7a, 704.5d: the ability is on the stack after the sacrificed token
// has ceased to exist, and it still resolves.
#[test]
fn the_food_ability_waits_on_the_stack_after_the_token_is_gone() {
    let (mut state, _, food) = goose_and_food();
    add_mana(&mut state, ALICE, ManaType::Green, FOOD_MANA);
    let before = life(&state, ALICE);

    eat(food).apply(&mut state, ALICE).unwrap();

    assert!(!state.objects.contains_key(&food));
    assert_eq!(state.stack.len(), 1);
    assert_eq!(life(&state, ALICE), before);
    assert_eq!(times_logged(&state, ALICE_SACRIFICED_FOOD), 1);
}

// CR 605.3b: Gilded Goose's "{T}, Sacrifice a Food: Add one mana of any
// color" is a mana ability, so the Food is gone as the mana is added. With
// one land, the Goose and one Food, the mana for the Food's {2} costs the
// Food itself, and no life is gained.
#[test]
fn the_food_that_gilded_goose_sacrifices_for_mana_gains_no_life() {
    let (mut state, goose, food) = goose_and_food();
    let land = permanent(&mut state, ALICE, TEMPLE_GARDEN);
    let before = life(&state, ALICE);
    assert!(offers_food_ability(&state, food));

    for permanent in [land, goose] {
        let ability_index = mana_ability_producing(&state, permanent, ManaType::Green);
        GameAction::ActivateManaAbility {
            object_id: permanent,
            ability_index,
        }
        .apply(&mut state, ALICE)
        .unwrap();
    }

    assert_eq!(times_logged(&state, ALICE_SACRIFICED_FOOD), 1);
    assert!(!offers_food_ability(&state, food));
    assert_illegal(eat(food).apply(&mut state, ALICE), NO_ABILITY_HERE);
    assert_eq!(life(&state, ALICE), before);
    assert!(state.stack.is_empty());
}
