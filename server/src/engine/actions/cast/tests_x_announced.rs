use crate::engine::actions::cast_spell_with;
use crate::engine::actions::tests_support::{
    assert_illegal, free_spell, in_hand, main_phase_game, ALICE,
};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::state::GameState;

use super::X_NOT_PAID;

const POOL: u32 = 5;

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

fn game_with_spell() -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    state.add_mana(ALICE, ManaType::Colorless, POOL);
    let spell = in_hand(&mut state, ALICE, double_x_spell());
    (state, spell)
}

fn request(object_id: ObjectId, mana_on_each_x: u32, x: Option<u32>) -> CastRequest {
    CastRequest {
        object_id,
        payment: Some(vec![paid_with(mana_on_each_x), paid_with(mana_on_each_x)]),
        targets: Some(vec![]),
        x,
        ..Default::default()
    }
}

#[test]
fn an_announced_x_of_zero_casts_without_asking() {
    let (mut state, spell) = game_with_spell();

    cast_spell_with(&mut state, ALICE, request(spell, 0, Some(0))).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.entries()[0].x, 0);
}

#[test]
fn an_announced_x_that_matches_the_payment_casts_with_that_x() {
    let (mut state, spell) = game_with_spell();

    cast_spell_with(&mut state, ALICE, request(spell, 2, Some(2))).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.entries()[0].x, 2);
}

#[test]
fn an_announced_x_that_differs_from_the_mana_on_x_is_illegal() {
    let (mut state, spell) = game_with_spell();

    let result = cast_spell_with(&mut state, ALICE, request(spell, 1, Some(2)));

    assert_illegal(result, X_NOT_PAID);
    assert!(state.stack.entries().is_empty());
}
