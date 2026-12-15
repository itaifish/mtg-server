use super::tests_helper::{
    add_object, add_watcher, triggers_from, two_player_game, watcher_definition,
};
use crate::game::event::{GameEvent, TriggerEvent};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn card_drawn_by_alice() -> GameEvent {
    GameEvent::CardDrawn {
        player_id: ALICE.into(),
    }
}

#[test]
fn battlefield_trigger_is_controlled_by_the_controller_of_its_source() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::CardDrawn, vec![]);
    state.objects.get_mut(&watcher).unwrap().controller = Some(BOB.into());

    state.emit_event(&card_drawn_by_alice());

    assert_eq!(state.pending_triggers.len(), 1);
    assert_eq!(state.pending_triggers[0].source_id, watcher);
    assert_eq!(state.pending_triggers[0].controller, BOB);
}

#[test]
fn graveyard_trigger_is_controlled_by_the_owner_of_the_graveyard() {
    let mut state = two_player_game();
    let definition = watcher_definition(ZoneType::Graveyard, TriggerEvent::CardDrawn, vec![]);
    let watcher = add_object(&mut state, BOB, definition);
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .graveyard
        .push(watcher);

    state.emit_event(&card_drawn_by_alice());

    assert_eq!(state.pending_triggers.len(), 1);
    assert_eq!(state.pending_triggers[0].controller, BOB);
}

#[test]
fn ability_does_not_trigger_outside_the_zone_it_functions_in() {
    let mut state = two_player_game();
    let definition = watcher_definition(ZoneType::Battlefield, TriggerEvent::CardDrawn, vec![]);
    let in_graveyard = add_object(&mut state, ALICE, definition.clone());
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .graveyard
        .push(in_graveyard);
    let in_hand = add_object(&mut state, ALICE, definition);
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .hand
        .insert(in_hand);

    state.emit_event(&card_drawn_by_alice());

    assert!(state.pending_triggers.is_empty());
}

#[test]
fn event_that_matches_no_trigger_adds_nothing() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::LifeGained, vec![]);

    state.emit_event(&card_drawn_by_alice());

    assert_eq!(triggers_from(&state, watcher), 0);
}
