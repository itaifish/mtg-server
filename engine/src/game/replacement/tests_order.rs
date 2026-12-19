use super::tests::{dies, enchantment, graveyard_hate, with_replacement};
use crate::game::ability::StaticAbility;
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

/// An enchantment with "If a card would be put into `watched`, put it into
/// `instead` instead."
fn redirect(state: &mut GameState, watched: ZoneType, instead: ZoneType) -> ObjectId {
    let ability = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone { zone: watched },
        filters: vec![],
        modification: EventModification::RedirectToZone(instead),
        is_self_replacement: false,
    };
    let id = add_object(state, ALICE, with_replacement(enchantment(), ability));
    state.battlefield.insert(id);
    id
}

/// A creature with "If this creature would die, put it into `instead`."
fn self_redirect(state: &mut GameState, instead: ZoneType) -> ObjectId {
    let ability = StaticAbility::Replacement {
        applies_to: dies(),
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::RedirectToZone(instead),
        is_self_replacement: true,
    };
    let definition = CardDefinition {
        card_types: vec![CardType::Creature],
        power: Some(2),
        toughness: Some(2),
        ..Default::default()
    };
    let id = add_object(state, BOB, with_replacement(definition, ability));
    state.battlefield.insert(id);
    id
}

#[test]
fn a_replacement_of_the_new_event_applies_after_the_first() {
    let mut state = two_player_game();
    graveyard_hate(&mut state, ALICE);
    redirect(&mut state, ZoneType::Exile, ZoneType::Hand);
    let creature = add_creature(&mut state, BOB, 2, 2);

    state.send_to_graveyard(creature);

    // CR 616.1f: going to exile is a new event that the second effect
    // replaces.
    assert!(state.player_zones[BOB].hand.contains(&creature));
}

#[test]
fn each_replacement_applies_once_to_an_event() {
    let mut state = two_player_game();
    graveyard_hate(&mut state, ALICE);
    redirect(&mut state, ZoneType::Exile, ZoneType::Graveyard);
    let creature = add_creature(&mut state, BOB, 2, 2);

    state.send_to_graveyard(creature);

    // CR 614.5: the graveyard effect already applied, so the object ends in
    // the graveyard the second effect named.
    assert_eq!(state.player_zones[BOB].graveyard, [creature]);
    assert!(state.pending_zone_changes.is_empty());
}

#[test]
fn a_self_replacement_applies_before_the_effects_of_other_objects() {
    let mut state = two_player_game();
    graveyard_hate(&mut state, ALICE);
    let creature = self_redirect(&mut state, ZoneType::Hand);

    state.send_to_graveyard(creature);

    // CR 616.1a: the creature goes to the hand, which the graveyard
    // effect does not watch, and nobody is asked.
    assert!(state.player_zones[BOB].hand.contains(&creature));
    assert!(state.pending_zone_changes.is_empty());
}

#[test]
fn effects_that_end_in_the_same_zone_need_no_choice() {
    let mut state = two_player_game();
    graveyard_hate(&mut state, ALICE);
    graveyard_hate(&mut state, BOB);
    let creature = add_creature(&mut state, BOB, 2, 2);

    state.send_to_graveyard(creature);

    assert!(state.exile.contains(&creature));
    assert!(state.pending_zone_changes.is_empty());
}

#[test]
fn effects_that_end_in_different_zones_wait_for_a_choice() {
    let mut state = two_player_game();
    graveyard_hate(&mut state, ALICE);
    redirect(&mut state, ZoneType::Graveyard, ZoneType::Hand);
    let creature = add_creature(&mut state, BOB, 2, 2);

    state.send_to_graveyard(creature);

    // CR 616.1: the creature stays until its controller chooses.
    assert!(state.battlefield.contains(&creature));
    assert_eq!(state.pending_zone_changes.len(), 1);
    assert_eq!(state.pending_zone_changes[0].object_id, creature);
}

#[test]
fn an_object_that_waits_on_a_choice_does_not_move_again() {
    let mut state = two_player_game();
    graveyard_hate(&mut state, ALICE);
    redirect(&mut state, ZoneType::Graveyard, ZoneType::Hand);
    let creature = add_creature(&mut state, BOB, 2, 2);

    state.send_to_graveyard(creature);
    state.send_to_graveyard(creature);

    assert_eq!(state.pending_zone_changes.len(), 1);
}
