use mtg_engine::engine::actions::cast::WAY_NOT_AVAILABLE;
use mtg_engine::engine::actions::cast_spell_with;
use mtg_engine::engine::actions::tests_support::{
    assert_illegal, cast_and_resolve, main_phase_game, registered, ALICE,
};
use mtg_engine::game::card::{CardType, ObjectId};
use mtg_engine::game::casting::{CastRequest, CastWay};
use mtg_engine::game::effect::combo::ComboEffect;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::state::tests_helper::add_object;
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::cast_way;

const RITUAL: &str = "Pyretic Ritual";
const PAST_IN_FLAMES: &str = "Past in Flames";
const PRINTED_FLASHBACK: CastWay = CastWay::Alternative(0);
/// {1}{R}, the mana cost of Pyretic Ritual.
const RITUAL_MANA: u32 = 2;

fn in_graveyard(state: &mut GameState, name: &str) -> ObjectId {
    let card = add_object(state, ALICE, registered(name));
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .graveyard
        .push(card);
    card
}

fn grant_flashback(state: &mut GameState) {
    let grant = ComboEffect::GrantFlashback {
        card_types: vec![CardType::Instant, CardType::Sorcery],
    };
    cast_and_resolve(state, grant.into(), vec![]).unwrap();
}

#[test]
fn flashback_from_past_in_flames_is_the_mana_cost_from_the_graveyard() {
    let mut state = main_phase_game();
    let ritual = in_graveyard(&mut state, RITUAL);
    grant_flashback(&mut state);

    let way = cast_way(&state, ritual, &api::CastWayEnum::Flashback).unwrap();
    assert_eq!(way, CastWay::Normal);

    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, RITUAL_MANA);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: ritual,
            targets: Some(vec![]),
            way: Some(way),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(state.stack.entries().len(), 1);
}

#[test]
fn flashback_is_refused_for_a_card_with_no_flashback() {
    let mut state = main_phase_game();
    let ritual = in_graveyard(&mut state, RITUAL);

    let result = cast_way(&state, ritual, &api::CastWayEnum::Flashback).map(|_| ());

    assert_illegal(result, WAY_NOT_AVAILABLE);
}

#[test]
fn a_printed_flashback_is_used_even_when_flashback_is_also_granted() {
    let mut state = main_phase_game();
    let past = in_graveyard(&mut state, PAST_IN_FLAMES);
    grant_flashback(&mut state);

    assert_eq!(
        cast_way(&state, past, &api::CastWayEnum::Flashback).unwrap(),
        PRINTED_FLASHBACK
    );
}
