use crate::engine::actions::tests_support::{
    assert_illegal, free_spell, in_hand, main_phase_game, ALICE,
};
use crate::engine::actions::{cast_spell, resolve_choice};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

use super::UNEQUAL_X;

const POOL: u32 = 5;
/// The most that X can be for {X}{X} with `POOL` mana.
const MAX_X: u32 = 2;

/// "You gain X life" for {X}{X}, the cost of Chalice of the Void.
fn double_x_spell() -> CardDefinition {
    CardDefinition {
        mana_cost: Some(ManaCost {
            symbols: vec![ManaSymbol::X, ManaSymbol::X],
        }),
        ..free_spell(
            CardType::Instant,
            Effect::GainLife {
                amount: Value::XValue,
                player: PlayerSpec::Controller,
            },
        )
    }
}

fn paid_with(count: u32) -> SymbolPayment {
    SymbolPayment {
        paid_with: vec![ManaType::Colorless; count as usize],
    }
}

fn game_with_pool() -> GameState {
    let mut state = main_phase_game();
    state.add_mana(ALICE, ManaType::Colorless, POOL);
    state
}

fn colorless_left(state: &GameState) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(ManaType::Colorless)
}

#[test]
fn a_payment_with_mana_on_x_announces_x() {
    let mut state = game_with_pool();
    let spell = in_hand(&mut state, ALICE, double_x_spell());
    let x_payment = paid_with(1);

    cast_spell(
        &mut state,
        ALICE,
        spell,
        &[x_payment.clone(), x_payment],
        vec![],
    )
    .unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.entries()[0].x, 1);
    assert_eq!(colorless_left(&state), POOL - 2);
}

#[test]
fn a_payment_with_no_mana_on_x_asks_for_x() {
    let mut state = game_with_pool();
    let spell = in_hand(&mut state, ALICE, double_x_spell());

    cast_spell(
        &mut state,
        ALICE,
        spell,
        &[paid_with(0), paid_with(0)],
        vec![],
    )
    .unwrap();

    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseNumber { min: 0, max: MAX_X }
    );
    assert!(state.stack.entries().is_empty());
}

#[test]
fn the_answer_to_the_x_question_sets_x_and_pays_from_the_pool() {
    let mut state = game_with_pool();
    let spell = in_hand(&mut state, ALICE, double_x_spell());
    cast_spell(
        &mut state,
        ALICE,
        spell,
        &[paid_with(0), paid_with(0)],
        vec![],
    )
    .unwrap();

    resolve_choice(&mut state, ALICE, DecisionAnswer::Number(1)).unwrap();

    assert_eq!(state.stack.entries()[0].x, 1);
    assert_eq!(colorless_left(&state), POOL - 2);
}

#[test]
fn an_x_answer_above_what_the_pool_pays_is_rejected_and_stays_pending() {
    let mut state = game_with_pool();
    let spell = in_hand(&mut state, ALICE, double_x_spell());
    cast_spell(
        &mut state,
        ALICE,
        spell,
        &[paid_with(0), paid_with(0)],
        vec![],
    )
    .unwrap();

    let result = resolve_choice(&mut state, ALICE, DecisionAnswer::Number(MAX_X + 1));

    assert!(result.is_err());
    assert!(state.pending_decision.is_some());
    assert!(state.stack.entries().is_empty());
}

#[test]
fn mana_on_only_one_of_two_x_symbols_is_illegal() {
    let mut state = game_with_pool();
    let spell = in_hand(&mut state, ALICE, double_x_spell());

    let result = cast_spell(
        &mut state,
        ALICE,
        spell,
        &[paid_with(1), paid_with(0)],
        vec![],
    );

    assert_illegal(result, UNEQUAL_X);
}
