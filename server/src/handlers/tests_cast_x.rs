use mtg_engine::game::mana::ManaType;
use mtg_engine::game::phases_and_steps::Phase;
use mtg_engine::game::state::tests_helper::{add_to_hand, two_player_game};
use mtg_engine::game::state::{DecisionKind, GameState};
use mtg_server_sdk::model::{ActionInput, AnnouncedX, CastSpellAction, SymbolPaymentEntry};

use super::gameplay::apply_action;

const ALICE: &str = "alice";
const POOL: u32 = 4;
const HOLD_PRIORITY: bool = true;

/// Alice holds Chalice of the Void ({X}{X}) with colorless mana in her pool.
fn fixture() -> (GameState, u64) {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    let chalice = add_to_hand(&mut state, "Chalice of the Void", ALICE);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Colorless, POOL);
    (state, chalice)
}

fn cast_with_no_mana_on_x(chalice: u64, x: Option<i32>) -> ActionInput {
    let empty = || SymbolPaymentEntry { paid_with: vec![] };
    ActionInput::CastSpell(CastSpellAction {
        object_id: chalice as i64,
        mana_payment: vec![empty(), empty()],
        targets: Some(vec![]),
        mode_choices: None,
        x: x.map(|x| AnnouncedX::try_from(x).unwrap()),
        cast_way: None,
        optional_costs: None,
    })
}

#[test]
fn an_explicit_x_of_zero_casts_without_asking_for_x() {
    let (mut state, chalice) = fixture();

    apply_action(
        &mut state,
        ALICE,
        &cast_with_no_mana_on_x(chalice, Some(0)),
        HOLD_PRIORITY,
    )
    .unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.entries()[0].x, 0);
}

#[test]
fn no_x_and_no_mana_on_x_asks_for_x() {
    let (mut state, chalice) = fixture();

    apply_action(
        &mut state,
        ALICE,
        &cast_with_no_mana_on_x(chalice, None),
        HOLD_PRIORITY,
    )
    .unwrap();

    assert!(matches!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseNumber { min: 0, .. }
    ));
}
