use mtg_engine::engine::legal_actions::for_player;
use mtg_engine::game::phases_and_steps::{CombatStep, Phase};
use mtg_engine::game::state::tests_helper::{add_to_hand, two_player_game};
use mtg_server_sdk::model as api;

use super::legal_action_info;
use super::tests_support::{add_permanent, ALICE, BOB};

fn player(player_id: &str) -> api::SpellTarget {
    api::SpellTarget::Player(api::PlayerTarget {
        player_id: player_id.into(),
    })
}

fn object(object_id: u64) -> api::SpellTarget {
    api::SpellTarget::Object(api::ObjectTarget {
        object_id: object_id as i64,
    })
}

#[test]
fn a_cast_action_sends_the_legal_targets_of_each_target() {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);
    let bears = add_permanent(&mut state, BOB, "Grizzly Bears");

    let cast = for_player(&state, ALICE)
        .into_iter()
        .map(|action| legal_action_info(action, &state))
        .find(|action| action.object_id == Some(bolt as i64))
        .unwrap();

    let requirements = cast.target_requirements.unwrap();
    assert_eq!(requirements.len(), 1);
    assert_eq!(
        requirements[0].legal_targets,
        vec![player(ALICE), player(BOB), object(bears)]
    );
}

#[test]
fn a_declare_attackers_action_sends_the_creatures_that_can_attack() {
    let mut state = two_player_game();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let bears = add_permanent(&mut state, ALICE, "Grizzly Bears");
    add_permanent(&mut state, BOB, "Grizzly Bears");

    let declare = for_player(&state, ALICE)
        .into_iter()
        .map(|action| legal_action_info(action, &state))
        .find(|action| action.action_type == api::LegalActionType::DeclareAttackers)
        .unwrap();

    assert_eq!(declare.attackers, Some(vec![bears as i64]));
}
