use super::tests_deck_tron::payment;
use super::tests_support::{
    add_mana, answer, game, in_hand, object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, resolve_choice};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const TITAN_COST: u32 = 8;

fn titan_waits_for_lands(state: &mut GameState) {
    let titan = in_hand(state, ALICE, "Sundering Titan");
    add_mana(state, ALICE, ManaType::Colorless, TITAN_COST);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: titan,
            payment: Some(payment(ManaType::Colorless, TITAN_COST)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    resolve(state);
}

fn in_graveyard(state: &GameState, object_id: ObjectId) -> bool {
    state.player_zones[BOB].graveyard.contains(&object_id)
}

fn legal_lands(state: &GameState) -> Vec<SpellTarget> {
    match &state
        .pending_decision
        .as_ref()
        .expect("a land question")
        .kind
    {
        DecisionKind::ChooseObjects {
            min: 1,
            max: 1,
            legal,
            ..
        } => legal.clone(),
        other => panic!("expected one land to choose, got {other:?}"),
    }
}

/// Each basic land type gets a question whose legal lands all have that
/// type, so every legal answer is right.
#[test]
fn each_basic_land_type_is_a_question_of_its_own() {
    let mut state = game();
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");
    let plains = permanent(&mut state, BOB, "Plains");

    titan_waits_for_lands(&mut state);
    let first = legal_lands(&state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(plains)]),
    );
    let second = legal_lands(&state);

    assert_eq!(first, vec![object(foundry), object(plains)]);
    assert_eq!(second, vec![object(foundry)]);
}

#[test]
fn a_dual_land_and_a_basic_can_cover_both_types() {
    let mut state = game();
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");
    let mountain = permanent(&mut state, BOB, "Mountain");

    titan_waits_for_lands(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(foundry)]),
    );
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(mountain)]),
    );

    assert!(state.pending_decision.is_none());
    assert!(in_graveyard(&state, foundry));
    assert!(in_graveyard(&state, mountain));
}

#[test]
fn a_land_cannot_stand_for_a_type_it_does_not_have() {
    let mut state = game();
    let plains = permanent(&mut state, BOB, "Plains");
    let mountain = permanent(&mut state, BOB, "Mountain");

    titan_waits_for_lands(&mut state);
    let result = resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(mountain)]),
    );

    assert!(result.is_err());
    assert_eq!(legal_lands(&state), vec![object(plains)]);
    assert!(!in_graveyard(&state, plains));
    assert!(!in_graveyard(&state, mountain));
}

#[test]
fn a_land_chosen_for_two_types_is_destroyed_once() {
    let mut state = game();
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");

    titan_waits_for_lands(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(foundry)]),
    );
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(foundry)]),
    );

    let copies = state.player_zones[BOB]
        .graveyard
        .iter()
        .filter(|id| **id == foundry)
        .count();
    assert_eq!(copies, 1);
}
