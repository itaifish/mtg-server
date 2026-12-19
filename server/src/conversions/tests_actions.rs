use mtg_engine::engine::actions::ActionError;
use mtg_engine::game::phases_and_steps::{CombatStep, Phase};
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::tests_helper::two_player_game;
use mtg_engine::game::state::{
    AttackTarget, AttackerInfo, AutoPassMode, BlockerInfo, DecisionAnswer,
};
use mtg_server_sdk::model as api;

use super::{ability_index, auto_pass_mode, object_id, object_ids};
use crate::conversions::TryConvert;

const BOB: &str = "bob";
const OBJECT_ID: i64 = 7;
const OTHER_OBJECT_ID: i64 = 9;
const NEGATIVE_ID: i64 = -1;
const CURRENT_TURN: u32 = 3;

fn is_illegal<T>(result: Result<T, ActionError>) -> bool {
    matches!(result, Err(ActionError::Illegal(_)))
}

#[test]
fn object_id_accepts_zero_and_positive_values() {
    assert_eq!(object_id(0).unwrap(), 0);
    assert_eq!(object_id(OBJECT_ID).unwrap(), 7);
    assert_eq!(object_id(i64::MAX).unwrap(), i64::MAX as u64);
}

#[test]
fn negative_object_id_is_a_client_error_and_does_not_wrap() {
    assert!(is_illegal(object_id(NEGATIVE_ID)));
    assert!(is_illegal(object_id(i64::MIN)));
}

#[test]
fn one_negative_id_rejects_the_whole_list() {
    assert_eq!(object_ids(&[OBJECT_ID, OTHER_OBJECT_ID]).unwrap(), [7, 9]);
    assert!(is_illegal(object_ids(&[OBJECT_ID, NEGATIVE_ID])));
    assert!(object_ids(&[]).unwrap().is_empty());
}

#[test]
fn negative_ability_index_is_a_client_error() {
    assert_eq!(ability_index(0).unwrap(), 0);
    assert_eq!(ability_index(2).unwrap(), 2);
    assert!(is_illegal(ability_index(-1)));
}

#[test]
fn attacker_entry_converts_and_rejects_a_negative_id() {
    let entry = |object_id| api::AttackerEntry {
        object_id,
        target_player_id: BOB.into(),
        target_planeswalker_id: None,
    };

    let attacker = AttackerInfo::try_convert(&entry(OBJECT_ID)).unwrap();
    assert_eq!(attacker.object_id, 7);
    assert!(matches!(attacker.target, AttackTarget::Player(id) if id == BOB));

    assert!(is_illegal(AttackerInfo::try_convert(&entry(NEGATIVE_ID))));
}

#[test]
fn blocker_entry_converts_and_rejects_a_negative_id_in_either_field() {
    let entry = |object_id, blocking_id| api::BlockerEntry {
        object_id,
        blocking_id,
    };

    let blocker = BlockerInfo::try_convert(&entry(OBJECT_ID, OTHER_OBJECT_ID)).unwrap();
    assert_eq!((blocker.object_id, blocker.blocking), (7, 9));

    assert!(is_illegal(BlockerInfo::try_convert(&entry(
        NEGATIVE_ID,
        OTHER_OBJECT_ID
    ))));
    assert!(is_illegal(BlockerInfo::try_convert(&entry(
        OBJECT_ID,
        NEGATIVE_ID
    ))));
}

#[test]
fn spell_target_converts_and_rejects_a_negative_object_id() {
    let player = api::SpellTarget::Player(api::PlayerTarget {
        player_id: BOB.into(),
    });
    let object = |object_id| api::SpellTarget::Object(api::ObjectTarget { object_id });

    assert_eq!(
        SpellTarget::try_convert(&player).unwrap(),
        SpellTarget::Player(BOB.into())
    );
    assert_eq!(
        SpellTarget::try_convert(&object(OBJECT_ID)).unwrap(),
        SpellTarget::Object(7)
    );
    assert!(is_illegal(SpellTarget::try_convert(&object(NEGATIVE_ID))));
}

#[test]
fn auto_pass_mode_covers_every_api_mode() {
    let action = |mode, stop_at_phase| api::SetAutoPassAction {
        mode,
        stop_at_phase,
    };
    let mut state = two_player_game();
    state.turn_number = CURRENT_TURN;

    assert_eq!(
        auto_pass_mode(&action(api::AutoPassModeEnum::None, None), &state),
        AutoPassMode::None
    );
    assert_eq!(
        auto_pass_mode(
            &action(api::AutoPassModeEnum::UntilStackOrTurn, None),
            &state
        ),
        AutoPassMode::UntilStackOrTurn {
            set_on_turn: CURRENT_TURN
        }
    );
    assert_eq!(
        auto_pass_mode(
            &action(
                api::AutoPassModeEnum::UntilPhase,
                Some(api::GamePhase::DeclareBlockers)
            ),
            &state
        ),
        AutoPassMode::UntilPhase(Phase::Combat(CombatStep::DeclareBlockers))
    );
    assert_eq!(
        auto_pass_mode(&action(api::AutoPassModeEnum::UntilPhase, None), &state),
        AutoPassMode::UntilPhase(Phase::PrecombatMain)
    );
}

#[test]
fn every_make_choice_answer_converts() {
    let yes_no = api::MakeChoiceAction::YesNo(api::YesNoAnswer { value: true });
    assert_eq!(
        DecisionAnswer::try_convert(&yes_no).unwrap(),
        DecisionAnswer::YesNo(true)
    );

    let objects = api::MakeChoiceAction::ChooseObjects(api::ChooseObjectsAnswer {
        targets: vec![api::SpellTarget::Object(api::ObjectTarget {
            object_id: OBJECT_ID,
        })],
    });
    assert_eq!(
        DecisionAnswer::try_convert(&objects).unwrap(),
        DecisionAnswer::Objects(vec![SpellTarget::Object(OBJECT_ID as u64)])
    );

    let number = api::MakeChoiceAction::ChooseNumber(api::ChooseNumberAnswer { value: 3 });
    assert_eq!(
        DecisionAnswer::try_convert(&number).unwrap(),
        DecisionAnswer::Number(3)
    );

    let modes = api::MakeChoiceAction::ChooseMode(api::ChooseModeAnswer {
        indices: vec![0, 2],
    });
    assert_eq!(
        DecisionAnswer::try_convert(&modes).unwrap(),
        DecisionAnswer::Modes(vec![0, 2])
    );

    let order = api::MakeChoiceAction::OrderObjects(api::OrderObjectsAnswer {
        object_ids: vec![OTHER_OBJECT_ID, OBJECT_ID],
    });
    assert_eq!(
        DecisionAnswer::try_convert(&order).unwrap(),
        DecisionAnswer::Order(vec![OTHER_OBJECT_ID as u64, OBJECT_ID as u64])
    );
}

#[test]
fn negative_choice_numbers_indices_and_order_ids_are_rejected() {
    let number = api::MakeChoiceAction::ChooseNumber(api::ChooseNumberAnswer { value: -1 });
    assert!(is_illegal(DecisionAnswer::try_convert(&number)));

    let modes = api::MakeChoiceAction::ChooseMode(api::ChooseModeAnswer {
        indices: vec![0, -1],
    });
    assert!(is_illegal(DecisionAnswer::try_convert(&modes)));

    let order = api::MakeChoiceAction::OrderObjects(api::OrderObjectsAnswer {
        object_ids: vec![OBJECT_ID, NEGATIVE_ID],
    });
    assert!(is_illegal(DecisionAnswer::try_convert(&order)));
}
