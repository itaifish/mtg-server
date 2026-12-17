use super::GameState;
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::game::card::Supertype;

const TOOLBOX_KEY: &str = "toolbox";
const WOLF: &str = "Young Wolf";

fn stored(state: &GameState) -> GameState {
    serde_json::from_value(serde_json::to_value(state).unwrap()).unwrap()
}

// A game with no Ring and no linked exile is stored as it was before
// these fields existed.
#[test]
fn a_game_with_no_ring_stores_no_toolbox_state() {
    let state = main_phase_game();

    let json = serde_json::to_value(&state).unwrap();

    assert!(json.get(TOOLBOX_KEY).is_none());
    assert!(stored(&state).toolbox.is_empty());
}

// CR 701.54a, 607.2a: the Ring-bearer and the linked exile survive a save.
#[test]
fn the_ring_and_a_linked_exile_survive_a_save() {
    let mut state = main_phase_game();
    let wolf = on_battlefield(&mut state, ALICE, registered(WOLF));
    let apparition = on_battlefield(&mut state, ALICE, registered("Skyclave Apparition"));
    let exiled = on_battlefield(&mut state, ALICE, registered(WOLF));
    state.tempt_with_ring(&ALICE.to_string());
    state.set_ring_bearer(&ALICE.to_string(), wolf);
    state.link_exiled_with(apparition, exiled);

    let loaded = stored(&state);

    assert_eq!(loaded.toolbox, state.toolbox);
    assert_eq!(loaded.ring_bearer_owner(wolf), Some(&ALICE.to_string()));
    let bearer = loaded.effective_card(wolf).unwrap();
    assert!(bearer.supertypes.contains(&Supertype::Legendary));
}

// CR 607.2a: a card is released to the leaves-the-battlefield ability once
// its source leaves, and is handed out once.
#[test]
fn a_linked_exile_is_released_when_its_source_leaves() {
    let mut state = main_phase_game();
    let apparition = on_battlefield(&mut state, ALICE, registered("Skyclave Apparition"));
    let exiled = on_battlefield(&mut state, ALICE, registered(WOLF));
    state.link_exiled_with(apparition, exiled);
    assert!(!state.has_released_exile(apparition));

    state.sacrifice(ALICE, apparition);

    assert!(state.has_released_exile(apparition));
    assert_eq!(state.take_released_exile(apparition), Some(exiled));
    assert_eq!(state.take_released_exile(apparition), None);
}
