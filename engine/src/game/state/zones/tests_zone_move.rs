use crate::game::card::ObjectId;
use crate::game::state::tests_helper::{add_creature, add_redirect, two_player_game};
use crate::game::state::{GameState, ZoneMove};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

/// Two effects replace a move to the graveyard and name different zones.
fn graveyard_choice(state: &mut GameState) {
    add_redirect(state, ALICE, ZoneType::Graveyard, ZoneType::Exile);
    add_redirect(state, ALICE, ZoneType::Graveyard, ZoneType::Hand);
}

fn spell_copy(state: &mut GameState) -> ObjectId {
    let copy = add_creature(state, BOB, 2, 2);
    state.battlefield.remove(&copy);
    state.objects.get_mut(&copy).unwrap().is_copy = true;
    copy
}

#[test]
fn an_object_that_moves_reports_moved() {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, BOB, 2, 2);

    let moved = state.send_to_graveyard(creature);

    assert_eq!(moved, ZoneMove::Moved);
    assert_eq!(state.player_zones[BOB].graveyard, [creature]);
}

#[test]
fn an_object_that_one_effect_sends_elsewhere_reports_moved() {
    let mut state = two_player_game();
    add_redirect(&mut state, ALICE, ZoneType::Graveyard, ZoneType::Exile);
    let creature = add_creature(&mut state, BOB, 2, 2);

    let moved = state.move_object(creature, ZoneType::Graveyard);

    assert_eq!(moved, ZoneMove::Moved);
    assert!(state.exile.contains(&creature));
}

// CR 616.1
#[test]
fn an_object_that_waits_on_a_replacement_choice_reports_waiting_and_stays() {
    let mut state = two_player_game();
    graveyard_choice(&mut state);
    let creature = add_creature(&mut state, BOB, 2, 2);

    let moved = state.send_to_graveyard(creature);

    assert_eq!(moved, ZoneMove::Waiting);
    assert!(state.battlefield.contains(&creature));
}

#[test]
fn an_object_that_already_waits_reports_waiting_again() {
    let mut state = two_player_game();
    graveyard_choice(&mut state);
    let creature = add_creature(&mut state, BOB, 2, 2);
    state.send_to_graveyard(creature);

    let moved = state.move_object(creature, ZoneType::Exile);

    assert_eq!(moved, ZoneMove::Waiting);
    assert_eq!(state.pending_zone_changes.len(), 1);
}

#[test]
fn a_permanent_whose_entry_waits_on_a_choice_reports_waiting() {
    let mut state = two_player_game();
    add_redirect(&mut state, ALICE, ZoneType::Battlefield, ZoneType::Exile);
    add_redirect(
        &mut state,
        ALICE,
        ZoneType::Battlefield,
        ZoneType::Graveyard,
    );
    let creature = add_creature(&mut state, BOB, 2, 2);
    state.battlefield.remove(&creature);
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .hand
        .insert(creature);

    let moved = state.move_onto_battlefield(creature, &BOB.to_string());

    assert_eq!(moved, ZoneMove::Waiting);
    assert!(state.is_in_hand(BOB, creature));
}

// CR 707.10a
#[test]
fn a_spell_copy_that_ceases_to_exist_reports_moved() {
    let mut state = two_player_game();
    graveyard_choice(&mut state);
    let copy = spell_copy(&mut state);

    let moved = state.send_to_graveyard(copy);

    assert_eq!(moved, ZoneMove::Moved);
    assert!(!state.objects.contains_key(&copy));
}
