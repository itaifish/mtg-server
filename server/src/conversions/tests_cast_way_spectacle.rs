//! CR 702.137a: the API names the spectacle cost as a cast way.

use mtg_engine::engine::actions::tests_support::{
    in_hand, main_phase_game, registered, ALICE, BOB,
};
use mtg_engine::engine::legal_actions::for_player;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastWay;
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::cast_way;
use crate::conversions::legal_actions::legal_action_info_for;

const SKEWER: &str = "Skewer the Critics";
const BOLT: &str = "Lightning Bolt";
const LIFE_LOST: u32 = 1;
const SPECTACLE: CastWay = CastWay::Alternative(0);
const SPECTACLE_COST: &str = "{R}";

/// The alternative costs of Alice's cast action for the card, as the API
/// sends them.
fn alternative_costs(state: &GameState, card: ObjectId) -> Option<Vec<api::AlternativeCost>> {
    for_player(state, ALICE)
        .into_iter()
        .map(|action| legal_action_info_for(action, state, ALICE))
        .find(|action| action.object_id == Some(card as i64))
        .and_then(|action| action.alternative_costs)
}

#[test]
fn the_spectacle_way_names_the_spectacle_cost_of_the_card() {
    let mut state = main_phase_game();
    let skewer = in_hand(&mut state, ALICE, registered(SKEWER));
    let bolt = in_hand(&mut state, ALICE, registered(BOLT));

    let way = cast_way(&state, skewer, &api::CastWayEnum::Spectacle);
    let no_such_cost = cast_way(&state, bolt, &api::CastWayEnum::Spectacle);

    assert_eq!(way.unwrap(), SPECTACLE);
    assert!(no_such_cost.is_err());
}

#[test]
fn the_cast_action_sends_the_spectacle_cost_once_an_opponent_lost_life() {
    let mut state = main_phase_game();
    let skewer = in_hand(&mut state, ALICE, registered(SKEWER));
    assert_eq!(alternative_costs(&state, skewer), None);

    state.lose_life(BOB, LIFE_LOST);

    assert_eq!(
        alternative_costs(&state, skewer),
        Some(vec![api::AlternativeCost {
            cast_way: api::CastWayEnum::Spectacle,
            mana_cost: vec![SPECTACLE_COST.to_string()],
            description: None,
        }])
    );
}
