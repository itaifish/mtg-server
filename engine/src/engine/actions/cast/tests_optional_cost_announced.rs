use super::INVALID_OPTIONAL_COST;
use crate::engine::actions::tests_support::{
    assert_illegal, in_hand, main_phase_game, on_battlefield, registered, ALICE,
};
use crate::engine::actions::{activate_mana_ability, cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::GameState;

const TRAINER: &str = "Thundertrap Trainer";
const ISLAND: &str = "Island";
const OFFSPRING: u32 = 0;
const NOT_AN_OPTIONAL_COST: u32 = 1;
const ISLAND_MANA_ABILITY: usize = 0;
/// {1}{U} and offspring {4}.
const MANA_WITH_OFFSPRING: usize = 6;
const MANA_COST: usize = 2;

fn islands(state: &mut GameState, count: usize) -> Vec<ObjectId> {
    (0..count)
        .map(|_| on_battlefield(state, ALICE, registered(ISLAND)))
        .collect()
}

/// Taps every land for mana, as a client that pays automatically does
/// before it sends the cast.
fn tap_all(state: &mut GameState, lands: &[ObjectId]) {
    for land in lands {
        activate_mana_ability(state, ALICE, *land, ISLAND_MANA_ABILITY).unwrap();
    }
}

fn blue(amount: usize) -> SymbolPayment {
    SymbolPayment {
        paid_with: vec![ManaType::Blue; amount],
    }
}

fn cast_trainer(
    state: &mut GameState,
    trainer: ObjectId,
    optional_costs: Option<Vec<u32>>,
    payment: Vec<SymbolPayment>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: trainer,
            targets: Some(vec![]),
            payment: Some(payment),
            optional_costs,
            ..Default::default()
        },
    )
}

fn pool_is_empty(state: &GameState) -> bool {
    state.get_player(ALICE).unwrap().mana_pool.is_empty()
}

// CR 601.2b, 601.2h: offspring announced with the cast joins the total cost,
// and the mana tapped for it pays all of it without a question.
#[test]
fn offspring_announced_with_the_cast_is_paid_with_the_mana_cost() {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    let lands = islands(&mut state, MANA_WITH_OFFSPRING);
    tap_all(&mut state, &lands);

    cast_trainer(
        &mut state,
        trainer,
        Some(vec![OFFSPRING]),
        vec![blue(1), blue(1), blue(4)],
    )
    .unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.stack.contains(&trainer));
    assert!(pool_is_empty(&state));
    let record = state.cast_record(trainer).unwrap();
    assert_eq!(record.optional_costs, vec![OFFSPRING]);
}

// CR 601.2b: an empty payment pays the announced total from the pool.
#[test]
fn offspring_announced_with_an_empty_payment_is_paid_from_the_pool() {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    let lands = islands(&mut state, MANA_WITH_OFFSPRING);
    tap_all(&mut state, &lands);

    cast_trainer(&mut state, trainer, Some(vec![OFFSPRING]), vec![]).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(pool_is_empty(&state));
    let record = state.cast_record(trainer).unwrap();
    assert_eq!(record.optional_costs, vec![OFFSPRING]);
}

// CR 601.2b: a player who announces no optional cost is not asked about
// offspring, though the untapped lands could pay for it.
#[test]
fn no_question_is_asked_when_the_cast_announces_no_optional_cost() {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    let lands = islands(&mut state, MANA_WITH_OFFSPRING);
    tap_all(&mut state, &lands[..MANA_COST]);

    cast_trainer(&mut state, trainer, Some(vec![]), vec![blue(1), blue(1)]).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.stack.contains(&trainer));
    assert!(lands[MANA_COST..]
        .iter()
        .all(|land| !state.objects[land].tapped));
    assert!(state
        .cast_record(trainer)
        .unwrap()
        .optional_costs
        .is_empty());
}

// CR 601.2b: a cast without the announcement still asks, as for an older
// client.
#[test]
fn a_cast_without_the_announcement_asks_for_the_optional_costs() {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    let lands = islands(&mut state, MANA_WITH_OFFSPRING);
    tap_all(&mut state, &lands[..MANA_COST]);

    cast_trainer(&mut state, trainer, None, vec![blue(1), blue(1)]).unwrap();

    assert!(state.pending_decision.is_some());
    assert!(!state.stack.contains(&trainer));
}

// CR 601.2h: partial payments are not allowed, so an announced cost the
// payment does not cover leaves the game as it was.
#[test]
fn offspring_announced_without_the_mana_for_it_is_refused() {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    let lands = islands(&mut state, MANA_COST);
    tap_all(&mut state, &lands);

    let result = cast_trainer(&mut state, trainer, Some(vec![OFFSPRING]), vec![]);

    assert!(result.is_err());
    assert!(!state.stack.contains(&trainer));
    assert!(state.is_in_hand(ALICE, trainer));
}

#[test]
fn an_index_that_is_not_an_optional_cost_is_refused() {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    let lands = islands(&mut state, MANA_COST);
    tap_all(&mut state, &lands);

    let result = cast_trainer(
        &mut state,
        trainer,
        Some(vec![NOT_AN_OPTIONAL_COST]),
        vec![blue(1), blue(1)],
    );

    assert_illegal(result, INVALID_OPTIONAL_COST);
}
