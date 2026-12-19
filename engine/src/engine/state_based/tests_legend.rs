use super::check;
use crate::engine::actions::tests_support::{on_battlefield, ALICE};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::Player;

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";

fn legendary(name: &str) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        card_types: vec![CardType::Creature],
        supertypes: vec![Supertype::Legendary],
        power: Some(2),
        toughness: Some(2),
        ..Default::default()
    }
}

#[test]
fn the_legend_rule_waits_for_one_choice_at_a_time() {
    let mut state = two_player_game();
    on_battlefield(&mut state, ALICE, legendary("Ragavan"));
    on_battlefield(&mut state, ALICE, legendary("Ragavan"));

    check(&mut state);
    let first = state.pending_decision.clone().unwrap();
    check(&mut state);

    assert_eq!(state.pending_decision.unwrap().prompt, first.prompt);
    assert_eq!(state.battlefield.len(), 2);
}

// CR 104.2a: with Bob and Carol left, the game goes on after Alice leaves.
#[test]
fn a_controller_who_left_the_game_keeps_the_oldest_legend() {
    let mut state = two_player_game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    let oldest = on_battlefield(&mut state, ALICE, legendary("Ragavan"));
    let newest = on_battlefield(&mut state, ALICE, legendary("Ragavan"));
    state.objects.get_mut(&oldest).unwrap().zone_timestamp = 1;
    state.objects.get_mut(&newest).unwrap().zone_timestamp = 2;
    state
        .living_turn_order
        .retain(|player_id| player_id != ALICE);

    check(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(state.battlefield.contains(&oldest));
    assert!(!state.battlefield.contains(&newest));
}
