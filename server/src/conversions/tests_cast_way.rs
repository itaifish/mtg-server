use mtg_engine::engine::actions::cast::WAY_NOT_AVAILABLE;
use mtg_engine::engine::actions::tests_support::{
    assert_illegal, in_hand, main_phase_game, registered, ALICE,
};
use mtg_engine::game::casting::CastWay;
use mtg_engine::game::zone::ZoneType;
use mtg_server_sdk::model as api;

use super::cast_way;

const PHOENIX: &str = "Detective's Phoenix";
const BESTOW_FROM_HAND: CastWay = CastWay::Alternative(0);
const BESTOW_FROM_GRAVEYARD: CastWay = CastWay::Alternative(1);

#[test]
fn the_normal_way_is_the_mana_cost() {
    let mut state = main_phase_game();
    let phoenix = in_hand(&mut state, ALICE, registered(PHOENIX));

    assert_eq!(
        cast_way(&state, phoenix, &api::CastWayEnum::Normal).unwrap(),
        CastWay::Normal
    );
}

#[test]
fn bestow_is_the_bestow_cost_of_the_zone_the_card_is_in() {
    let mut state = main_phase_game();
    let phoenix = in_hand(&mut state, ALICE, registered(PHOENIX));

    assert_eq!(
        cast_way(&state, phoenix, &api::CastWayEnum::Bestow).unwrap(),
        BESTOW_FROM_HAND
    );
    state.move_object(phoenix, ZoneType::Graveyard);
    assert_eq!(
        cast_way(&state, phoenix, &api::CastWayEnum::Bestow).unwrap(),
        BESTOW_FROM_GRAVEYARD
    );
}

#[test]
fn a_way_the_card_does_not_have_is_refused() {
    let mut state = main_phase_game();
    let phoenix = in_hand(&mut state, ALICE, registered(PHOENIX));

    let result = cast_way(&state, phoenix, &api::CastWayEnum::Dash).map(|_| ());

    assert_illegal(result, WAY_NOT_AVAILABLE);
}
