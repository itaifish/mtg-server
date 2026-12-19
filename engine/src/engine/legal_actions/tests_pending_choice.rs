use super::{for_player, LegalAction};
use crate::engine::actions::play_land;
use crate::engine::actions::tests_support::{main_phase_game, ALICE, BOB};
use crate::game::state::tests_helper::add_to_hand;

const SHOCK_LAND: &str = "Sacred Foundry";

#[test]
fn a_pending_choice_leaves_only_a_concession() {
    let mut state = main_phase_game();
    let shock_land = add_to_hand(&mut state, SHOCK_LAND, ALICE);
    assert!(for_player(&state, ALICE).contains(&LegalAction::PassPriority));

    play_land(&mut state, ALICE, shock_land).unwrap();

    assert_eq!(
        for_player(&state, ALICE),
        vec![LegalAction::Concede, LegalAction::MakeChoice]
    );
    assert_eq!(for_player(&state, BOB), vec![LegalAction::Concede]);
}
