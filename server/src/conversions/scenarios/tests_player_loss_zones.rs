use mtg_engine::cards::tests_support::{game, in_graveyard, in_hand, in_library, ALICE, BOB};
use mtg_engine::engine::state_based;
use mtg_engine::game::state::{GameState, GameStatus, Player};

use crate::conversions::game_state_output;

const CAROL: &str = "carol";
const BOLT: &str = "Lightning Bolt";
const LIBRARY: [&str; 2] = ["Mountain", "Island"];
const HAND_CARDS: i32 = 1;
const LIBRARY_CARDS: i32 = 2;
const GRAVEYARD_CARDS: usize = 1;

/// Bob holds a card in each of his hand, library and graveyard and is at
/// 0 life.
fn bob_at_zero(state: &mut GameState) {
    in_hand(state, BOB, BOLT);
    in_library(state, BOB, &LIBRARY);
    in_graveyard(state, BOB, BOLT);
    state.get_player_mut(BOB).unwrap().life_total = 0;
}

#[test]
fn the_loser_of_a_two_player_game_keeps_the_counts_of_each_zone() {
    let mut state = game();
    bob_at_zero(&mut state);

    state_based::check(&mut state);

    assert_eq!(state.status, GameStatus::Finished);
    let view = game_state_output(&state, Some(ALICE));
    let bob = view
        .players
        .iter()
        .find(|player| player.player_id == BOB)
        .unwrap();
    assert_eq!(bob.hand_size, HAND_CARDS);
    assert_eq!(bob.library_size, LIBRARY_CARDS);
    let graveyard = view
        .graveyards
        .unwrap()
        .into_iter()
        .find(|zone| zone.player_id == BOB)
        .expect("Bob's graveyard");
    assert_eq!(graveyard.cards.len(), GRAVEYARD_CARDS);
}

/// CR 800.4a: in a game that goes on, the cards of the player who left
/// leave with them.
#[test]
fn a_player_who_leaves_a_game_that_goes_on_takes_their_cards() {
    let mut state = game();
    state.add_player(Player::new(CAROL, "Carol"));
    bob_at_zero(&mut state);

    state_based::check(&mut state);

    assert_eq!(state.status, GameStatus::InProgress);
    assert!(!state.player_zones.contains_key(BOB));
    assert!(state.objects.values().all(|card| card.owner != BOB));
}
