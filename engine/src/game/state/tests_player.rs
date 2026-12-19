use super::tests_helper::{add_creature, add_to_hand, two_player_game};
use super::{GameState, Player};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const CAROL: &str = "carol";
const TEST_RNG_SEED: u64 = 7;

#[test]
fn add_player_seats_the_player_last_with_empty_zones() {
    let mut state = two_player_game();

    state.add_player(Player::new(CAROL, "Carol"));

    assert!(state.has_player(CAROL));
    assert_eq!(state.starting_turn_order, [ALICE, BOB, CAROL]);
    assert_eq!(state.living_turn_order, [ALICE, BOB, CAROL]);
    let zones = &state.player_zones[CAROL];
    assert!(zones.library.is_empty());
    assert!(zones.hand.is_empty());
    assert!(zones.graveyard.is_empty());
}

#[test]
fn new_seats_every_player_in_the_given_order() {
    let state = GameState::new(
        "game",
        "Game",
        vec![Player::new(BOB, "Bob"), Player::new(ALICE, "Alice")],
        TEST_RNG_SEED,
    );

    assert_eq!(state.starting_turn_order, [BOB, ALICE]);
    assert_eq!(state.living_turn_order, [BOB, ALICE]);
    assert_eq!(state.players.len(), 2);
    assert!(state.player_zones.contains_key(ALICE));
    assert!(state.player_zones.contains_key(BOB));
}

#[test]
fn remove_player_removes_the_seat_the_zones_and_the_objects_of_that_player() {
    let mut state = two_player_game();
    let in_hand = add_to_hand(&mut state, "Mountain", BOB);
    let on_battlefield = add_creature(&mut state, BOB, 2, 2);
    let kept = add_creature(&mut state, ALICE, 2, 2);

    state.remove_player(BOB);

    assert!(!state.has_player(BOB));
    assert_eq!(state.starting_turn_order, [ALICE]);
    assert_eq!(state.living_turn_order, [ALICE]);
    assert!(!state.player_zones.contains_key(BOB));
    assert!(!state.objects.contains_key(&in_hand));
    assert!(!state.objects.contains_key(&on_battlefield));
    assert!(!state.battlefield.contains(&on_battlefield));
    assert!(state.battlefield.contains(&kept));
}

#[test]
fn eliminate_player_keeps_the_player_in_the_starting_order() {
    let mut state = two_player_game();
    state.add_player(Player::new(CAROL, "Carol"));
    let on_battlefield = add_creature(&mut state, BOB, 2, 2);

    state.eliminate_player(BOB);

    assert!(state.get_player(BOB).unwrap().has_lost);
    assert_eq!(state.starting_turn_order, [ALICE, BOB, CAROL]);
    assert_eq!(state.living_turn_order, [ALICE, CAROL]);
    assert!(!state.objects.contains_key(&on_battlefield));
}
