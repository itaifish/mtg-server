use super::tests_deck_tron::payment;
use super::tests_support::{
    add_mana, answer, game, in_hand, object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, resolve_choice};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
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

#[test]
fn the_choice_allows_one_land_for_several_types() {
    let mut state = game();
    permanent(&mut state, BOB, "Sacred Foundry");

    titan_waits_for_lands(&mut state);

    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseObjects {
            min: 2,
            max: 2,
            allow_repeats: true,
            ..
        }
    ));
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
        DecisionAnswer::Objects(vec![object(mountain), object(foundry)]),
    );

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
        DecisionAnswer::Objects(vec![object(plains), object(plains)]),
    );

    assert!(result.is_err());
    assert!(state.pending_decision.is_some());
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
        DecisionAnswer::Objects(vec![object(foundry), object(foundry)]),
    );

    let copies = state.player_zones[BOB]
        .graveyard
        .iter()
        .filter(|id| **id == foundry)
        .count();
    assert_eq!(copies, 1);
}
