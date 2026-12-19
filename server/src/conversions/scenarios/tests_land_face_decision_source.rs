use mtg_engine::cards::tests_support::{game, in_hand, ALICE};
use mtg_engine::engine::actions::play_land;
use mtg_engine::game::state::GameState;

use crate::conversions::pending_decision_info;

const LAND_FACES: [(&str, &str); 3] = [
    ("Sink into Stupor", "Soporific Springs"),
    ("Hydroelectric Specimen", "Hydroelectric Laboratory"),
    ("Sea Gate Restoration", "Sea Gate, Reborn"),
];
const SHOCK_LAND: &str = "Steam Vents";

fn decision_source_name(state: &GameState) -> Option<String> {
    let decision = state.pending_decision.as_ref().expect("a pending decision");
    pending_decision_info(state, decision).source_name
}

// CR 712.12
#[test]
fn the_entry_payment_of_a_land_face_names_the_land_face() {
    for (front, land) in LAND_FACES {
        let mut state = game();
        let card = in_hand(&mut state, ALICE, front);

        play_land(&mut state, ALICE, card).unwrap();

        assert_eq!(
            decision_source_name(&state).as_deref(),
            Some(land),
            "{front}"
        );
    }
}

#[test]
fn the_entry_payment_of_a_land_names_the_land() {
    let mut state = game();
    let card = in_hand(&mut state, ALICE, SHOCK_LAND);

    play_land(&mut state, ALICE, card).unwrap();

    assert_eq!(decision_source_name(&state).as_deref(), Some(SHOCK_LAND));
}
