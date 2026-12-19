use mtg_engine::action::GameAction;
use mtg_engine::engine::actions::ActionError;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::phases_and_steps::Phase;
use mtg_engine::game::state::tests_helper::{add_to_hand, two_player_game};
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model::{ActionInput, CastSpellAction};

use super::apply_action;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const TRAINER: &str = "Thundertrap Trainer";
const OFFSPRING: i32 = 0;
const NEGATIVE_INDEX: i32 = -1;
/// {1}{U} and offspring {4}.
const MANA_WITH_OFFSPRING: u32 = 6;

/// Alice holds Thundertrap Trainer with six blue mana in her pool.
fn fixture() -> (GameState, u64) {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    let trainer = add_to_hand(&mut state, TRAINER, ALICE);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Blue, MANA_WITH_OFFSPRING);
    (state, trainer)
}

fn cast(trainer: u64, optional_costs: Option<Vec<i32>>) -> ActionInput {
    ActionInput::CastSpell(CastSpellAction {
        object_id: trainer as i64,
        mana_payment: vec![],
        targets: Some(vec![]),
        mode_choices: None,
        x: None,
        cast_way: None,
        optional_costs,
    })
}

// CR 601.2b: the optional costs sent with the cast reach the logged request.
#[test]
fn optional_costs_sent_with_the_cast_are_paid_and_logged() {
    let (mut state, trainer) = fixture();

    let logged = apply_action(
        &mut state,
        ALICE,
        &cast(trainer, Some(vec![OFFSPRING])),
        false,
    )
    .unwrap();

    let GameAction::CastSpell { request, .. } = logged else {
        panic!("a cast: {logged:?}");
    };
    assert_eq!(request.optional_costs, Some(vec![OFFSPRING as u32]));
    assert!(state.stack.contains(&trainer));
    assert!(state.pending_decision.is_none());
    assert!(state.has_priority(BOB));
}

#[test]
fn a_cast_without_optional_costs_logs_none() {
    let (mut state, trainer) = fixture();

    let logged = apply_action(&mut state, ALICE, &cast(trainer, None), false).unwrap();

    let GameAction::CastSpell { request, .. } = logged else {
        panic!("a cast: {logged:?}");
    };
    assert_eq!(request.optional_costs, None);
    assert!(state.pending_decision.is_some());
}

#[test]
fn a_negative_optional_cost_index_is_refused() {
    let (mut state, trainer) = fixture();

    let result = apply_action(
        &mut state,
        ALICE,
        &cast(trainer, Some(vec![NEGATIVE_INDEX])),
        false,
    );

    assert!(matches!(result, Err(ActionError::Illegal(_))));
    assert!(state.stack.is_empty());
}
