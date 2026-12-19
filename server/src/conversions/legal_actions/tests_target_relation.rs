//! CR 115.1: the API lists, for each choice of an earlier target, what a
//! later target can be.

use mtg_engine::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use mtg_engine::engine::legal_actions::for_player;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::state::{GameState, Player};
use mtg_server_sdk::model as api;

use super::legal_action_info_for;

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const BLAZE: &str = "Searing Blaze";
const BOLT: &str = "Lightning Bolt";
const SIZE: i32 = 2;
const FIRST_TARGET: i32 = 0;

fn three_player_game() -> GameState {
    let mut state = main_phase_game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    state
}

fn player(id: &str) -> api::SpellTarget {
    api::SpellTarget::Player(api::PlayerTarget {
        player_id: id.to_string(),
    })
}

fn object(id: ObjectId) -> api::SpellTarget {
    api::SpellTarget::Object(api::ObjectTarget {
        object_id: id as i64,
    })
}

/// The targets of Alice's cast action for the card, as the API sends them.
fn listed_targets(state: &GameState, card: ObjectId) -> Vec<api::TargetRequirement> {
    for_player(state, ALICE)
        .into_iter()
        .map(|action| legal_action_info_for(action, state, ALICE))
        .find(|action| {
            action.action_type == api::LegalActionType::CastSpell
                && action.object_id == Some(card as i64)
        })
        .and_then(|action| action.target_requirements)
        .unwrap()
}

#[test]
fn a_related_target_is_sent_with_its_choices_for_each_earlier_target() {
    let mut state = three_player_game();
    let blaze = in_hand(&mut state, ALICE, registered(BLAZE));
    let bobs = on_battlefield(&mut state, BOB, creature(SIZE, SIZE));
    let carols = on_battlefield(&mut state, CAROL, creature(SIZE, SIZE));

    let requirements = listed_targets(&state, blaze);

    assert_eq!(
        requirements[0],
        api::TargetRequirement {
            valid_kinds: vec![api::TargetKind::Player, api::TargetKind::Planeswalker],
            legal_targets: vec![player(BOB), player(CAROL)],
            relation: None,
        }
    );
    assert_eq!(
        requirements[1],
        api::TargetRequirement {
            valid_kinds: vec![api::TargetKind::Creature],
            legal_targets: vec![object(bobs), object(carols)],
            relation: Some(api::TargetRelation {
                of_target: FIRST_TARGET,
                choices: vec![
                    api::RelatedTargets {
                        earlier_target: player(BOB),
                        legal_targets: vec![object(bobs)],
                    },
                    api::RelatedTargets {
                        earlier_target: player(CAROL),
                        legal_targets: vec![object(carols)],
                    },
                ],
            }),
        }
    );
}

#[test]
fn a_target_with_no_relation_is_sent_without_one() {
    let mut state = three_player_game();
    let bolt = in_hand(&mut state, ALICE, registered(BOLT));

    let requirements = listed_targets(&state, bolt);

    assert_eq!(requirements[0].relation, None);
}
