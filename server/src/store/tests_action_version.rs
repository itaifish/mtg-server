//! Every action the engine accepts advances the action count, which is the
//! version a conditional read compares.

use super::action::GameAction;
use crate::cards::card_by_name;
use crate::engine::actions::ActionError;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::phases_and_steps::Phase;
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::{add_creature, add_object, add_to_hand, two_player_game};
use crate::game::state::{AutoPassMode, DecisionAnswer, GameState};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const BOMBARDMENT: &str = "Goblin Bombardment";
const CHARM: &str = "Thraben Charm";
const CHARM_MANA: u32 = 2;
const FIRST_ABILITY: usize = 0;
const FIRST_OPTION: u32 = 0;
const NO_SUCH_OBJECT: u64 = 9_999;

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

fn bombardment_at_bob(object_id: u64) -> GameAction {
    GameAction::ActivateAbility {
        object_id,
        ability_index: FIRST_ABILITY,
        targets: vec![SpellTarget::Player(BOB.into())],
        payment: vec![],
        hold_priority: true,
    }
}

/// Applies the action and returns how far the action count moved.
fn advance(state: &mut GameState, player_id: &str, action: &GameAction) -> u64 {
    let before = state.action_count;
    action.apply(state, player_id).unwrap();
    state.action_count - before
}

#[test]
fn an_action_that_only_sets_a_decision_advances_the_count() {
    let mut state = main_phase_game();
    let bombardment = permanent(&mut state, ALICE, BOMBARDMENT);
    add_creature(&mut state, ALICE, 1, 1);

    let advanced = advance(&mut state, ALICE, &bombardment_at_bob(bombardment));

    assert!(state.pending_decision.is_some());
    assert!(state.stack.is_empty());
    assert!(advanced > 0);
}

#[test]
fn the_answer_to_the_decision_advances_the_count_again() {
    let mut state = main_phase_game();
    let bombardment = permanent(&mut state, ALICE, BOMBARDMENT);
    add_creature(&mut state, ALICE, 1, 1);
    advance(&mut state, ALICE, &bombardment_at_bob(bombardment));
    let answer = GameAction::MakeChoice {
        answer: DecisionAnswer::Modes(vec![FIRST_OPTION]),
    };

    let advanced = advance(&mut state, ALICE, &answer);

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.len(), 1);
    assert!(advanced > 0);
}

// CR 601.2b: a modal spell cast with no modes asks its caster for them.
#[test]
fn a_cast_that_stops_to_ask_for_its_modes_advances_the_count() {
    let mut state = main_phase_game();
    let charm = add_to_hand(&mut state, CHARM, ALICE);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::White, CHARM_MANA);
    let white = SymbolPayment {
        paid_with: vec![ManaType::White],
    };
    let cast = GameAction::CastSpell {
        request: Box::new(CastRequest {
            object_id: charm,
            payment: Some(vec![white.clone(), white]),
            ..Default::default()
        }),
        hold_priority: false,
    };

    let advanced = advance(&mut state, ALICE, &cast);

    assert!(state.pending_decision.is_some());
    assert!(state.stack.is_empty());
    assert!(advanced > 0);
}

#[test]
fn an_action_that_changes_only_the_auto_pass_mode_advances_the_count() {
    let mut state = main_phase_game();
    let action = GameAction::SetAutoPass {
        mode: AutoPassMode::None,
    };

    assert_eq!(advance(&mut state, BOB, &action), 1);
}

#[test]
fn a_refused_action_leaves_the_count() {
    let mut state = main_phase_game();
    let before = state.action_count;

    let result = bombardment_at_bob(NO_SUCH_OBJECT).apply(&mut state, ALICE);

    assert!(matches!(result, Err(ActionError::Illegal(_))));
    assert_eq!(state.action_count, before);
}
