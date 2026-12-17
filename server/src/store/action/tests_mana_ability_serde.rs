use super::GameAction;
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::game::card::ObjectId;

const FOREST: &str = "Forest";
const FOREST_MANA: usize = 0;
const SOURCE: ObjectId = 7;
const CHOSEN: ObjectId = 42;
const PAID_FOR: ObjectId = 43;

/// The action as a build without `chosen_permanent` and `paying_for` wrote
/// it to the action log.
fn logged_before_the_choice_fields(object_id: ObjectId) -> String {
    format!(
        r#"{{"type":"activateManaAbility","object_id":{object_id},"ability_index":{FOREST_MANA}}}"#
    )
}

#[test]
fn an_action_logged_before_the_choice_fields_reads_with_no_choice() {
    let json = logged_before_the_choice_fields(SOURCE);

    let action: GameAction = serde_json::from_str(&json).unwrap();

    let GameAction::ActivateManaAbility {
        object_id,
        ability_index,
        chosen_permanent,
        paying_for,
    } = action
    else {
        panic!("{action:?} is not a mana ability action");
    };
    assert_eq!(object_id, SOURCE);
    assert_eq!(ability_index, FOREST_MANA);
    assert_eq!(chosen_permanent, None);
    assert_eq!(paying_for, None);
}

#[test]
fn an_action_logged_before_the_choice_fields_replays() {
    let mut state = main_phase_game();
    let forest = on_battlefield(&mut state, ALICE, registered(FOREST));
    let json = logged_before_the_choice_fields(forest);
    let action: GameAction = serde_json::from_str(&json).unwrap();

    action.apply(&mut state, ALICE).unwrap();

    assert!(state.objects[&forest].tapped);
}

#[test]
fn the_choice_fields_round_trip_through_the_action_log() {
    let action = GameAction::ActivateManaAbility {
        object_id: SOURCE,
        ability_index: FOREST_MANA,
        chosen_permanent: Some(CHOSEN),
        paying_for: Some(PAID_FOR),
    };

    let json = serde_json::to_string(&action).unwrap();
    let decoded: GameAction = serde_json::from_str(&json).unwrap();

    let GameAction::ActivateManaAbility {
        chosen_permanent,
        paying_for,
        ..
    } = decoded
    else {
        panic!("{decoded:?} is not a mana ability action");
    };
    assert_eq!(chosen_permanent, Some(CHOSEN));
    assert_eq!(paying_for, Some(PAID_FOR));
}
