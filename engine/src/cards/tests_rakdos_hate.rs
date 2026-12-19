use super::tests_support::{game, in_hand, in_library, permanent, ALICE, BOB};
use crate::engine::actions::pregame::begin_with_opening_hand_permanent;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::{GameState, GameStatus};

fn before_first_turn(state: &mut GameState) {
    state.status = GameStatus::InProgress;
    state.turn_number = 1;
    state.phase = Phase::Beginning(BeginningStep::Untap);
    for player in &mut state.players {
        player.pregame.has_kept = true;
        player.pregame.opening_hand = state
            .player_zones
            .get(&player.id)
            .map(|zones| zones.hand.clone())
            .unwrap_or_default();
    }
}

// CR 103.6a
#[test]
fn a_leyline_in_the_opening_hand_can_begin_the_game_on_the_battlefield() {
    let mut state = game();
    let leyline = in_hand(&mut state, ALICE, "Leyline of the Void");
    before_first_turn(&mut state);

    begin_with_opening_hand_permanent(&mut state, ALICE, leyline).unwrap();

    assert!(state.battlefield.contains(&leyline));
    assert!(!state.is_in_hand(ALICE, leyline));
}

#[test]
fn a_leyline_drawn_later_cannot_begin_the_game_on_the_battlefield() {
    let mut state = game();
    in_hand(&mut state, ALICE, "Swamp");
    before_first_turn(&mut state);
    let leyline = in_hand(&mut state, ALICE, "Leyline of the Void");

    assert!(begin_with_opening_hand_permanent(&mut state, ALICE, leyline).is_err());
}

// CR 614.1a: a card an opponent would put into their graveyard goes to
// exile instead.
#[test]
fn an_opponents_card_is_exiled_instead_of_going_to_the_graveyard() {
    let mut state = game();
    permanent(&mut state, ALICE, "Leyline of the Void");
    let bob_card = in_library(&mut state, BOB, &["Lightning Bolt"])[0];
    let alice_card = in_library(&mut state, ALICE, &["Lightning Bolt"])[0];

    state.send_to_graveyard(bob_card);
    state.send_to_graveyard(alice_card);

    assert!(state.exile.contains(&bob_card));
    assert!(!state.player_zones[BOB].graveyard.contains(&bob_card));
    assert!(state.player_zones[ALICE].graveyard.contains(&alice_card));
    assert!(!state.exile.contains(&alice_card));
}
