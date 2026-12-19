//! CR 601.2f: March of Otherworldly Light's "{2} less for each white card
//! exiled" is a reduction, so Trinisphere's floor applies after it.

use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield, ALICE, BOB};
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const MARCH: &str = "March of Otherworldly Light";
const WHITE_CARD: &str = "Solitude";
/// An artifact with mana value 1.
const TARGET: &str = "Amulet of Vigor";
/// Trinisphere: a spell costs at least this much mana.
const FLOOR: u32 = 3;

fn card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    in_hand(state, owner, card_by_name(name).unwrap().clone())
}

/// Trinisphere and Bob's Amulet of Vigor are on the battlefield. Alice
/// holds March and `white_cards` white cards, and has `white_mana` white
/// mana.
fn game_under_trinisphere(
    white_cards: usize,
    white_mana: u32,
) -> (GameState, ObjectId, Vec<ObjectId>) {
    let mut state = main_phase_game();
    on_battlefield(
        &mut state,
        ALICE,
        card_by_name("Trinisphere").unwrap().clone(),
    );
    let target = on_battlefield(&mut state, BOB, card_by_name(TARGET).unwrap().clone());
    let exiled = (0..white_cards)
        .map(|_| card(&mut state, ALICE, WHITE_CARD))
        .collect();
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::White, white_mana);
    (state, target, exiled)
}

fn cast_march(
    state: &mut GameState,
    target: ObjectId,
    x: u32,
    exiled: Vec<ObjectId>,
) -> Result<(), ActionError> {
    let march = card(state, ALICE, MARCH);
    let request = CastRequest {
        object_id: march,
        targets: Some(vec![SpellTarget::Object(target)]),
        x: Some(x),
        cost_objects: Some(exiled),
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).map(|_| ())
}

fn white_left(state: &GameState) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(ManaType::White)
}

#[test]
fn march_for_x_one_with_one_card_exiled_costs_three_under_trinisphere() {
    let (mut state, target, exiled) = game_under_trinisphere(1, FLOOR);
    cast_march(&mut state, target, 1, exiled).unwrap();
    assert_eq!(white_left(&state), 0);
}

#[test]
fn march_for_x_one_with_one_card_exiled_is_refused_with_two_mana_under_trinisphere() {
    let (mut state, target, exiled) = game_under_trinisphere(1, FLOOR - 1);
    assert!(cast_march(&mut state, target, 1, exiled).is_err());
}

#[test]
fn march_for_x_four_with_two_cards_exiled_costs_three_under_trinisphere() {
    let (mut state, target, exiled) = game_under_trinisphere(2, FLOOR);
    cast_march(&mut state, target, 4, exiled).unwrap();
    assert_eq!(white_left(&state), 0);
}
