use super::tests_affinity_support::is_on_battlefield;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, in_library, life, object, permanent,
    player, resolve, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::game::card::{ObjectId, Supertype};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const PLUS_ONE: usize = 0;
const MINUS_TWO: usize = 1;
const MINUS_SEVEN: usize = 2;
const STARTING_LIFE: i32 = 20;

fn cast_ob(state: &mut GameState) -> ObjectId {
    let ob = in_hand(state, ALICE, "Ob Nixilis, the Adversary");
    add_mana(state, ALICE, ManaType::Black, 2);
    add_mana(state, ALICE, ManaType::Red, 1);
    cast(state, ALICE, ob, vec![]).unwrap();
    ob
}

fn devils(state: &GameState) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|id| state.objects[id].definition.name == "Devil")
        .collect()
}

// CR 702.153a: the copy is a token, is not legendary, and has loyalty
// equal to the power of the sacrificed creature.
#[test]
fn casualty_copies_ob_nixilis_as_a_token_with_two_loyalty() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    cast_ob(&mut state);
    assert!(state.pending_decision.is_some());
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bears)]),
    );
    settle(&mut state);

    let copies: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|id| state.objects[id].definition.name == "Ob Nixilis, the Adversary")
        .collect();
    assert_eq!(copies.len(), 2);
    let token = copies
        .iter()
        .copied()
        .find(|id| state.objects[id].is_token())
        .expect("a token copy");
    let original = copies
        .iter()
        .copied()
        .find(|id| !state.objects[id].is_token())
        .expect("the card");
    assert_eq!(state.objects[&token].total_loyalty(), 2);
    assert!(!state.objects[&token]
        .definition
        .supertypes
        .contains(&Supertype::Legendary));
    assert_eq!(state.objects[&original].total_loyalty(), 3);
    assert!(!is_on_battlefield(&state, bears));
}

#[test]
fn casualty_may_be_declined() {
    let mut state = game();
    let ob = cast_ob(&mut state);
    permanent(&mut state, ALICE, "Grizzly Bears");
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    settle(&mut state);

    assert!(is_on_battlefield(&state, ob));
    assert_eq!(
        state
            .battlefield
            .iter()
            .filter(|id| state.objects[id].definition.name == "Ob Nixilis, the Adversary")
            .count(),
        1
    );
}

#[test]
fn ob_plus_one_makes_the_opponent_discard_or_lose_life() {
    let mut state = game();
    let ob = cast_ob(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    settle(&mut state);
    let bob_card = in_hand(&mut state, BOB, "Lightning Bolt");

    state.turn_trackers.loyalty_activated_at.clear();
    activate_ability(&mut state, ALICE, ob, PLUS_ONE, vec![], &[]).unwrap();
    resolve(&mut state);
    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, BOB);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![1]));

    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
    assert!(hand_contains(&state, BOB, bob_card));

    state.objects.get_mut(&ob).unwrap().loyalty_counters = 3;
    state.turn_trackers.loyalty_activated_at.clear();
    activate_ability(&mut state, ALICE, ob, PLUS_ONE, vec![], &[]).unwrap();
    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![0]));
    answer(
        &mut state,
        BOB,
        DecisionAnswer::Objects(vec![object(bob_card)]),
    );

    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
    assert!(graveyard(&state, BOB).contains(&bob_card));
}

fn hand_contains(state: &GameState, player_id: &str, object_id: ObjectId) -> bool {
    state.player_zones[player_id].hand.contains(&object_id)
}

#[test]
fn ob_plus_one_gains_life_with_a_devil() {
    let mut state = game();
    let ob = cast_ob(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    settle(&mut state);
    activate_ability(&mut state, ALICE, ob, MINUS_TWO, vec![], &[]).unwrap();
    resolve(&mut state);
    assert_eq!(devils(&state).len(), 1);
    let bob_card = in_hand(&mut state, BOB, "Lightning Bolt");

    state.turn_trackers.loyalty_activated_at.clear();
    activate_ability(&mut state, ALICE, ob, PLUS_ONE, vec![], &[]).unwrap();
    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![0]));
    answer(
        &mut state,
        BOB,
        DecisionAnswer::Objects(vec![object(bob_card)]),
    );

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
}

#[test]
fn ob_minus_two_makes_a_devil_that_deals_damage_when_it_dies() {
    let mut state = game();
    let ob = cast_ob(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    settle(&mut state);
    in_library(&mut state, BOB, &["Lightning Bolt"]);

    activate_ability(&mut state, ALICE, ob, MINUS_TWO, vec![], &[]).unwrap();
    resolve(&mut state);
    let devil = devils(&state)[0];
    let card = state.effective_card(devil).unwrap();
    assert_eq!((card.power, card.toughness), (Some(1), Some(1)));
    assert_eq!(card.colors, vec![crate::game::mana::Color::Red]);

    state.destroy(devil);
    crate::engine::actions::check_state_and_triggers(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}

#[test]
fn ob_minus_seven_draws_seven_and_loses_seven() {
    let mut state = game();
    let ob = cast_ob(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    settle(&mut state);
    state.objects.get_mut(&ob).unwrap().loyalty_counters = 7;
    in_library(&mut state, BOB, &["Lightning Bolt"; 7]);

    activate_ability(&mut state, ALICE, ob, MINUS_SEVEN, vec![player(BOB)], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, BOB).len(), 7);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 7);
}

#[test]
fn casualty_requires_a_creature_the_caster_controls() {
    let mut state = game();
    cast_ob(&mut state);
    let opponent_creature = permanent(&mut state, BOB, "Grizzly Bears");

    let result = crate::engine::actions::resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(opponent_creature)]),
    );
    assert!(result.is_err());
    assert_eq!(
        state
            .battlefield
            .iter()
            .filter(|id| state.objects[id].definition.name == "Ob Nixilis, the Adversary")
            .count(),
        0
    );
}
