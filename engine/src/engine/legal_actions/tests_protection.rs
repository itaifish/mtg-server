use super::{for_player, LegalAction};
use crate::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::state::GameState;

/// A red spell with one creature or planeswalker target.
const RED_REMOVAL: &str = "Galvanic Discharge";
/// Protection from black and from red.
const PROTECTED: &str = "Sanctifier en-Vec";

fn lists_cast(state: &GameState, spell: ObjectId) -> bool {
    for_player(state, ALICE).into_iter().any(
        |action| matches!(action, LegalAction::CastSpell { object_id, .. } if object_id == spell),
    )
}

// CR 702.16b: a creature with protection from red can't be the target of a
// red spell. The soak found Galvanic Discharge listed when the only creature
// had protection from red, so no target could be chosen.
#[test]
fn a_spell_whose_only_targets_have_protection_from_it_is_not_listed() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, registered(RED_REMOVAL));
    on_battlefield(&mut state, BOB, registered(PROTECTED));

    assert!(!lists_cast(&state, spell));
}

#[test]
fn a_spell_is_listed_when_one_target_has_no_protection_from_it() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, registered(RED_REMOVAL));
    on_battlefield(&mut state, BOB, registered(PROTECTED));
    on_battlefield(&mut state, BOB, creature(2, 2));

    assert!(lists_cast(&state, spell));
}
