use super::tests_support::{
    cast_and_resolve, chosen, creature, graveyard, main_phase_game, object_targets, on_battlefield,
    ALICE, BOB,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter};
use crate::game::effect::{ControllerFilter, Filter, Selector, TargetKind};
use crate::game::event::object_matches_filters;
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::zone::ZoneType;

const FRONT_NAME: &str = "Front Face";
const BACK_NAME: &str = "Back Face";
const FRONT_GENERIC_COST: u32 = 2;
const BACK_LOYALTY: u32 = 3;

fn back_face() -> CardDefinition {
    CardDefinition {
        name: BACK_NAME.into(),
        card_types: vec![CardType::Planeswalker],
        loyalty: Some(BACK_LOYALTY),
        ..Default::default()
    }
}

fn double_faced() -> CardDefinition {
    CardDefinition {
        name: FRONT_NAME.into(),
        mana_cost: Some(ManaCost {
            symbols: vec![ManaSymbol::Generic(FRONT_GENERIC_COST)],
        }),
        back_face: Some(Box::new(back_face())),
        ..creature(1, 1)
    }
}

fn exile_and_return_target() -> ExtendedEffect {
    ExtendedEffect::ExileAndReturnTransformed {
        target: chosen(0, TargetKind::Creature),
    }
}

#[test]
fn a_double_faced_card_returns_transformed_under_its_owners_control() {
    let mut state = main_phase_game();
    let card = on_battlefield(&mut state, BOB, double_faced());

    cast_and_resolve(
        &mut state,
        exile_and_return_target().into(),
        object_targets(&[card]),
    )
    .unwrap();

    assert!(state.battlefield.contains(&card));
    let returned = &state.objects[&card];
    assert_eq!(returned.definition.name, BACK_NAME);
    assert_eq!(returned.controller(), BOB);
    assert_eq!(returned.loyalty_counters, BACK_LOYALTY);
}

#[test]
fn a_card_that_is_not_double_faced_stays_in_exile() {
    let mut state = main_phase_game();
    let card = on_battlefield(&mut state, BOB, creature(1, 1));

    cast_and_resolve(
        &mut state,
        exile_and_return_target().into(),
        object_targets(&[card]),
    )
    .unwrap();

    assert!(state.exile.contains(&card));
    assert!(!state.battlefield.contains(&card));
}

#[test]
fn a_transformed_permanent_has_the_mana_value_of_its_front_face() {
    let mut state = main_phase_game();
    let card = on_battlefield(&mut state, ALICE, double_faced());

    state.objects.get_mut(&card).unwrap().transform();

    assert_eq!(state.objects[&card].definition.name, BACK_NAME);
    assert_eq!(state.mana_value(card), FRONT_GENERIC_COST);
}

#[test]
fn a_transformed_planeswalker_that_leaves_is_not_a_creature_that_left() {
    let mut state = main_phase_game();
    let card = on_battlefield(&mut state, ALICE, double_faced());
    state.objects.get_mut(&card).unwrap().transform();

    state.move_object(card, ZoneType::Graveyard);

    assert!(!state
        .turn_trackers
        .creatures_left_battlefield
        .contains(&card));
    assert!(graveyard(&state, ALICE).contains(&card));
    assert_eq!(state.objects[&card].definition.name, FRONT_NAME);
}

#[test]
fn a_token_copy_of_a_double_faced_permanent_cannot_transform() {
    let mut state = main_phase_game();
    let card = on_battlefield(&mut state, ALICE, double_faced());
    let copy_it = ExtendedEffect::CreateTokenCopies {
        selector: Selector::Permanents {
            controller: ControllerFilter::You,
            filters: vec![Filter::Extended(ExtendedFilter::CardType(
                CardType::Creature,
            ))],
        },
    };

    cast_and_resolve(&mut state, copy_it.into(), vec![]).unwrap();

    let token = *state
        .battlefield
        .iter()
        .find(|id| **id != card)
        .expect("the token copy");
    assert!(state.objects[&token].definition.back_face.is_none());
}

#[test]
fn a_nontoken_permanent_that_entered_this_turn_matches_entered_this_turn() {
    let mut state = main_phase_game();
    let card = on_battlefield(&mut state, ALICE, creature(1, 1));
    state.move_object(card, ZoneType::Exile);
    state.move_onto_battlefield(card, &ALICE.to_string());

    let entered = [Filter::Extended(ExtendedFilter::EnteredThisTurn)];
    assert!(state.entered_battlefield_this_turn(card));
    assert!(object_matches_filters(&state, card, &entered));
}
