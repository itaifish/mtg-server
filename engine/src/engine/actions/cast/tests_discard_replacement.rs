use crate::engine::actions::cast_spell_with;
use crate::engine::actions::tests_support::{
    graveyard, in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::tests_helper::add_object;
use crate::game::state::GameState;

const VISION: &str = "Twinned Vision";
const DISCARDED: &str = "Mountain";
/// {1}{U/R}{U/R}, the mana of the flashback cost.
const FLASHBACK_MANA: u32 = 3;

fn vision_in_graveyard(state: &mut GameState) -> ObjectId {
    let vision = add_object(state, ALICE, registered(VISION));
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .graveyard
        .push(vision);
    vision
}

/// Casts Twinned Vision for its flashback cost, discarding a Mountain, and
/// returns the Mountain.
fn flashback_discarding_a_card(state: &mut GameState) -> ObjectId {
    let vision = vision_in_graveyard(state);
    let discarded = in_hand(state, ALICE, registered(DISCARDED));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Blue, FLASHBACK_MANA);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: vision,
            targets: Some(vec![]),
            cost_objects: Some(vec![discarded]),
            ..Default::default()
        },
    )
    .unwrap();
    discarded
}

#[test]
fn rest_in_peace_exiles_the_card_discarded_for_a_cost() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, registered("Rest in Peace"));

    let discarded = flashback_discarding_a_card(&mut state);

    assert!(state.exile.contains(&discarded));
    assert!(graveyard(&state, ALICE).is_empty());
}

#[test]
fn leyline_of_the_void_exiles_the_card_an_opponent_discards_for_a_cost() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, BOB, registered("Leyline of the Void"));

    let discarded = flashback_discarding_a_card(&mut state);

    assert!(state.exile.contains(&discarded));
    assert!(graveyard(&state, ALICE).is_empty());
}
