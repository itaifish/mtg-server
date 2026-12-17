use mtg_server_sdk::model::{
    ActionInput, ActivateAbilityAction, ObjectTarget, PlayerTarget, SpellTarget,
};

use super::gameplay::{apply_action, game_state_view, is_known, legal_actions_view};
use crate::cards::card_by_name;
use crate::deck::format::Format;
use crate::game::phases_and_steps::Phase;
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::{GameState, Timestamp};
use crate::player_tokens::PlayerTokens;
use crate::store::StoredGame;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const BOMBARDMENT: &str = "Goblin Bombardment";
const YAWGMOTH: &str = "Yawgmoth, Thran Physician";
const FIRST_ABILITY: i32 = 0;
const NOW_MILLIS: u64 = 1_000;
const SACRIFICE_A_CREATURE: &str = "Choose an object to pay Sacrifice a creature";
const SACRIFICE_ANOTHER_CREATURE: &str = "Choose an object to pay Sacrifice another creature";

fn main_phase_game() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    state
}

fn permanent(state: &mut GameState, owner: &str, name: &str) -> u64 {
    let id = add_object(state, owner, card_by_name(name).unwrap().clone());
    state.battlefield.insert(id);
    id
}

fn activate(object_id: u64, target: SpellTarget) -> ActionInput {
    ActionInput::ActivateAbility(ActivateAbilityAction {
        object_id: object_id as i64,
        ability_index: FIRST_ABILITY,
        targets: Some(vec![target]),
        mana_payment: None,
    })
}

/// The prompt that a client reads when it asks for the game and for the
/// legal actions with the action count it knew before the last action.
fn prompts_for_known_count(state: GameState, known: i32) -> [Option<String>; 2] {
    let actions = legal_actions_view(&state, ALICE, Some(known));
    assert_eq!(actions.not_modified, None);
    let game = StoredGame::new(state, PlayerTokens::default(), Format::Modern);
    let view = game_state_view(
        &game,
        Some(ALICE),
        Some(known),
        Timestamp::from_millis(NOW_MILLIS),
    );
    assert_eq!(view.not_modified, None);
    [
        view.pending_decision.map(|decision| decision.prompt),
        actions.pending_decision.map(|decision| decision.prompt),
    ]
}

#[test]
fn an_activation_that_asks_what_to_sacrifice_is_new_to_a_client_that_knew_the_count_before() {
    let mut state = main_phase_game();
    let bombardment = permanent(&mut state, ALICE, BOMBARDMENT);
    add_creature(&mut state, ALICE, 1, 1);
    let known = state.action_count as i32;
    let bob = SpellTarget::Player(PlayerTarget {
        player_id: BOB.into(),
    });

    apply_action(&mut state, ALICE, &activate(bombardment, bob), false).unwrap();

    assert!(state.stack.is_empty());
    assert!(!is_known(&state, Some(known)));
    assert_eq!(
        prompts_for_known_count(state, known),
        [
            Some(SACRIFICE_A_CREATURE.to_string()),
            Some(SACRIFICE_A_CREATURE.to_string())
        ]
    );
}

#[test]
fn yawgmoth_asking_what_to_sacrifice_is_new_to_a_client_that_knew_the_count_before() {
    let mut state = main_phase_game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    add_creature(&mut state, ALICE, 1, 1);
    let target = add_creature(&mut state, BOB, 2, 2);
    let known = state.action_count as i32;
    let target = SpellTarget::Object(ObjectTarget {
        object_id: target as i64,
    });

    apply_action(&mut state, ALICE, &activate(yawgmoth, target), false).unwrap();

    assert!(!is_known(&state, Some(known)));
    assert_eq!(
        prompts_for_known_count(state, known),
        [
            Some(SACRIFICE_ANOTHER_CREATURE.to_string()),
            Some(SACRIFICE_ANOTHER_CREATURE.to_string())
        ]
    );
}

#[test]
fn a_client_that_read_the_decision_holds_the_state_until_the_answer() {
    let mut state = main_phase_game();
    let bombardment = permanent(&mut state, ALICE, BOMBARDMENT);
    add_creature(&mut state, ALICE, 1, 1);
    let bob = SpellTarget::Player(PlayerTarget {
        player_id: BOB.into(),
    });

    apply_action(&mut state, ALICE, &activate(bombardment, bob), false).unwrap();

    assert!(is_known(&state, Some(state.action_count as i32)));
}
