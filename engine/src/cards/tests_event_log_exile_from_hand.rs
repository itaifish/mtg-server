use super::tests_allosaurus_support::{choose_objects, start_next_upkeep};
use super::tests_ponza_support::{bobs_turn, zone_of};
use super::tests_support::{
    add_mana, cast, game, in_hand, in_library, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::check_state_and_triggers;
use crate::game::mana::ManaType;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const SEER: &str = "Thought-Knot Seer";
const OCULUS: &str = "Abhorrent Oculus";
const BOLT: &str = "Lightning Bolt";
const TITAN: &str = "Primeval Titan";
const SEER_MANA: u32 = 4;
const MILLED: &str = "milled";

fn log(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

#[test]
fn a_card_thought_knot_seer_takes_is_logged_as_exiled_from_its_owners_hand() {
    let mut state = game();
    let bolt = in_hand(&mut state, BOB, BOLT);
    let seer = in_hand(&mut state, ALICE, SEER);
    add_mana(&mut state, ALICE, ManaType::Colorless, SEER_MANA);

    cast(&mut state, ALICE, seer, vec![]).unwrap();
    resolve(&mut state);
    check_state_and_triggers(&mut state);
    resolve(&mut state);
    if state.pending_decision.is_some() {
        choose_objects(&mut state, ALICE, &[bolt]);
    }

    assert_eq!(zone_of(&state, bolt), Some(ZoneType::Exile));
    let log = log(&state);
    let expected = format!("{BOLT} was exiled from Bob's hand");
    assert!(log.contains(&expected), "{expected:?} not in {log:?}");
    assert!(
        !log.iter().any(|entry| entry.starts_with("Bob exiled")),
        "{log:?}"
    );
}

// CR 701.62a: manifest dread puts the other card into the graveyard, which
// is not a mill (CR 701.17a).
#[test]
fn the_card_manifest_dread_puts_into_the_graveyard_is_not_logged_as_milled() {
    let mut state = game();
    permanent(&mut state, ALICE, OCULUS);
    let looked = in_library(&mut state, ALICE, &[BOLT, TITAN]);
    bobs_turn(&mut state);

    start_next_upkeep(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[looked[1]]);

    assert_eq!(zone_of(&state, looked[0]), Some(ZoneType::Graveyard));
    let log = log(&state);
    let expected = format!("{BOLT} was put into Alice's graveyard from their library");
    assert!(log.contains(&expected), "{expected:?} not in {log:?}");
    assert!(!log.iter().any(|entry| entry.contains(MILLED)), "{log:?}");
}
