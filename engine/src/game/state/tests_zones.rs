use super::tests_helper::{
    add_creature, add_object, add_to_hand, add_watcher, triggers_from, two_player_game,
};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const UNKNOWN_OBJECT: ObjectId = 999;

fn token_definition() -> CardDefinition {
    CardDefinition {
        name: "Token".into(),
        card_types: vec![CardType::Creature],
        power: Some(1),
        toughness: Some(1),
        ..Default::default()
    }
}

#[test]
fn object_from_no_zone_enters_without_leaving_a_zone() {
    let mut state = two_player_game();
    let enters_watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![],
    );
    let leaves_library_watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::LeavesZone {
            zone: ZoneType::Library,
        },
        vec![],
    );
    let token = add_object(&mut state, ALICE, token_definition());

    state.move_object(token, ZoneType::Battlefield);

    assert!(state.battlefield.contains(&token));
    assert_eq!(triggers_from(&state, enters_watcher), 1);
    assert_eq!(triggers_from(&state, leaves_library_watcher), 0);
}

#[test]
fn zone_change_event_names_the_zone_the_object_left() {
    let mut state = two_player_game();
    let from_hand_watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::ZoneTransition {
            from: ZoneType::Hand,
            to: ZoneType::Battlefield,
        },
        vec![],
    );
    let from_library_watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::ZoneTransition {
            from: ZoneType::Library,
            to: ZoneType::Battlefield,
        },
        vec![],
    );
    let card = add_to_hand(&mut state, "Mountain", ALICE);

    state.move_object(card, ZoneType::Battlefield);

    assert_eq!(triggers_from(&state, from_hand_watcher), 1);
    assert_eq!(triggers_from(&state, from_library_watcher), 0);
}

#[test]
fn zone_change_event_names_the_controller_of_the_object() {
    let mut state = two_player_game();
    let alice_watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::ControlledBy(TriggerPlayerRef::You)],
    );
    let bob_watcher = add_watcher(
        &mut state,
        BOB,
        TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::ControlledBy(TriggerPlayerRef::You)],
    );
    let creature = add_creature(&mut state, ALICE, 2, 2);
    state.objects.get_mut(&creature).unwrap().controller = Some(BOB.into());

    state.send_to_graveyard(creature);

    assert!(state.player_zones[ALICE].graveyard.contains(&creature));
    assert_eq!(triggers_from(&state, alice_watcher), 0);
    assert_eq!(triggers_from(&state, bob_watcher), 1);
}

#[test]
fn moving_an_id_with_no_object_emits_no_event() {
    let mut state = two_player_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![],
    );
    state.exile.insert(UNKNOWN_OBJECT);

    state.move_object(UNKNOWN_OBJECT, ZoneType::Battlefield);

    assert!(state.battlefield.contains(&UNKNOWN_OBJECT));
    assert!(!state.exile.contains(&UNKNOWN_OBJECT));
    assert_eq!(triggers_from(&state, watcher), 0);
}
