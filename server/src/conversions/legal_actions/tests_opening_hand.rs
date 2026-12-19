use mtg_engine::engine::legal_actions::LegalAction;
use mtg_engine::game::state::tests_helper::{add_to_hand, two_player_game};
use mtg_server_sdk::model as api;

use super::legal_action_info;

const ALICE: &str = "alice";
const LEYLINE: &str = "Leyline of the Guildpact";
const DEVOURER: &str = "Devourer of Destiny";

fn opening_hand_action(name: &str) -> (u64, api::LegalAction) {
    let mut state = two_player_game();
    let object_id = add_to_hand(&mut state, name, ALICE);
    let action = LegalAction::RevealOpeningHand { object_id };
    (object_id, legal_action_info(action, &state))
}

// CR 103.6a
#[test]
fn a_card_that_begins_on_the_battlefield_says_so() {
    let (leyline, action) = opening_hand_action(LEYLINE);

    assert_eq!(action.action_type, api::LegalActionType::RevealOpeningHand);
    assert_eq!(action.object_id, Some(leyline as i64));
    assert_eq!(
        action.description.as_deref(),
        Some("Begin the game with Leyline of the Guildpact on the battlefield")
    );
}

// CR 103.6b
#[test]
fn a_card_that_is_revealed_says_so() {
    let (_, action) = opening_hand_action(DEVOURER);

    assert_eq!(
        action.description.as_deref(),
        Some("Reveal Devourer of Destiny from your opening hand")
    );
}
