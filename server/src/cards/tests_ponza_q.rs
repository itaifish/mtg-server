use super::tests_affinity_support::choose;
use super::tests_ponza_support::{
    alice_has_priority, bobs_turn, is_on_battlefield, no, yes, zone_of,
};
use super::tests_support::{
    add_mana, answer, cast, game, hand, in_hand, in_library, life, object, permanent, player,
    resolve, tokens_named, ALICE, BOB,
};
use super::tests_toolbox_support::pool;
use crate::engine::actions::activate_ability;
use crate::engine::actions::legality::ACTIVATION_CONDITION_UNMET;
use crate::engine::actions::tests_support::assert_illegal;
use crate::game::card::{CardType, ObjectId};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const Q: &str = "Q, Stacking the Deck";
const BOLT: &str = "Lightning Bolt";
const EMPERION: &str = "Platinum Emperion";
const STARTING_LIFE: i32 = 20;
const BOLT_DAMAGE: i32 = 3;
const GRANTED: usize = 0;
const LANDS_IN_LIBRARY: usize = 6;

/// Casts Q with a library of basic lands and one copy of `nonland`, and
/// resolves Q and its trigger. Returns Q and the nonland card.
fn q_finds(state: &mut GameState, nonland: &str) -> (ObjectId, ObjectId) {
    let mut names = vec!["Plains"; LANDS_IN_LIBRARY];
    names.push(nonland);
    let found = *in_library(state, ALICE, &names).last().unwrap();
    let q = in_hand(state, ALICE, Q);
    add_mana(state, ALICE, ManaType::Red, 4);
    cast(state, ALICE, q, vec![]).unwrap();
    resolve(state);
    resolve(state);
    (q, found)
}

fn exile_abilities(state: &GameState, object_id: ObjectId) -> usize {
    state.objects[&object_id]
        .definition
        .abilities
        .activated_in(ZoneType::Exile)
        .len()
}

/// Activates the ability Q gave `card`, exiling the card named `cost` from
/// Alice's hand.
fn activate_granted(state: &mut GameState, card: ObjectId, cost: &str) {
    activate_ability(state, ALICE, card, GRANTED, vec![], &[]).unwrap();
    choose(state, ALICE, cost);
}

#[test]
fn q_exiles_cards_until_a_nonland_card_and_gives_it_the_ability() {
    let mut state = game();

    let (q, bolt) = q_finds(&mut state, BOLT);

    assert!(is_on_battlefield(&state, q));
    assert_eq!(zone_of(&state, bolt), Some(ZoneType::Exile));
    assert_eq!(exile_abilities(&state, bolt), 1);
    let exiled_lands: Vec<ObjectId> = state
        .exile
        .iter()
        .copied()
        .filter(|card| *card != bolt)
        .collect();
    for land in &exiled_lands {
        let card = &state.objects[land];
        assert!(card.definition.card_types.contains(&CardType::Land));
        assert_eq!(exile_abilities(&state, *land), 0);
    }
    let in_library = state.player_zones[ALICE].library.len();
    assert_eq!(exiled_lands.len() + in_library, LANDS_IN_LIBRARY);
}

#[test]
fn q_exiles_the_whole_library_when_it_holds_only_lands() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Plains", "Mountain"]);
    let q = in_hand(&mut state, ALICE, Q);
    add_mana(&mut state, ALICE, ManaType::Red, 4);

    cast(&mut state, ALICE, q, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.player_zones[ALICE].library.is_empty());
    assert_eq!(state.exile.len(), 2);
}

#[test]
fn the_exiled_card_makes_a_copy_that_its_owner_casts_for_its_mana_cost() {
    let mut state = game();
    let (_, bolt) = q_finds(&mut state, BOLT);
    let fodder = in_hand(&mut state, ALICE, "Plains");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    activate_granted(&mut state, bolt, "Plains");
    assert_eq!(zone_of(&state, fodder), Some(ZoneType::Exile));
    resolve(&mut state);
    yes(&mut state, ALICE);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );

    assert_eq!(pool(&state, ALICE, ManaType::Red), 0);
    assert_eq!(state.stack.entries().len(), 1);
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - BOLT_DAMAGE);
    assert_eq!(zone_of(&state, bolt), Some(ZoneType::Exile));
    assert_eq!(exile_abilities(&state, bolt), 1);
    let copies = state
        .objects
        .values()
        .filter(|card| card.definition.name == BOLT)
        .count();
    assert_eq!(copies, 1, "the copy ceased to exist");
}

#[test]
fn the_copy_of_a_permanent_card_becomes_a_token_without_the_ability() {
    let mut state = game();
    let (_, emperion) = q_finds(&mut state, EMPERION);
    in_hand(&mut state, ALICE, "Plains");
    add_mana(&mut state, ALICE, ManaType::Colorless, 8);

    activate_granted(&mut state, emperion, "Plains");
    resolve(&mut state);
    yes(&mut state, ALICE);
    resolve(&mut state);

    let tokens = tokens_named(&state, EMPERION);
    assert_eq!(tokens.len(), 1);
    assert_eq!(exile_abilities(&state, tokens[0]), 0);
    assert!(state.life_total_cant_change(ALICE));
    assert_eq!(zone_of(&state, emperion), Some(ZoneType::Exile));
}

#[test]
fn the_copy_ceases_to_exist_when_its_cost_cannot_be_paid() {
    let mut state = game();
    let (_, bolt) = q_finds(&mut state, BOLT);
    in_hand(&mut state, ALICE, "Plains");
    let before = state.objects.len();

    activate_granted(&mut state, bolt, "Plains");
    resolve(&mut state);
    yes(&mut state, ALICE);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(state.objects.len(), before);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

#[test]
fn the_owner_may_decline_to_cast_the_copy() {
    let mut state = game();
    let (_, bolt) = q_finds(&mut state, BOLT);
    let fodder = in_hand(&mut state, ALICE, "Plains");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    activate_granted(&mut state, bolt, "Plains");
    resolve(&mut state);
    no(&mut state, ALICE);

    assert!(state.stack.is_empty());
    assert_eq!(pool(&state, ALICE, ManaType::Red), 1);
    assert_eq!(zone_of(&state, fodder), Some(ZoneType::Exile));
    assert!(hand(&state, ALICE).is_empty());
}

#[test]
fn the_ability_needs_a_card_in_hand_to_exile() {
    let mut state = game();
    let (_, bolt) = q_finds(&mut state, BOLT);

    assert!(activate_ability(&mut state, ALICE, bolt, GRANTED, vec![], &[]).is_err());
}

#[test]
fn the_ability_is_activated_only_during_the_turn_of_the_owner() {
    let mut state = game();
    let (_, bolt) = q_finds(&mut state, BOLT);
    in_hand(&mut state, ALICE, "Plains");
    bobs_turn(&mut state);
    alice_has_priority(&mut state);

    assert_illegal(
        activate_ability(&mut state, ALICE, bolt, GRANTED, vec![], &[]),
        ACTIVATION_CONDITION_UNMET,
    );
}

#[test]
fn an_opponent_cannot_activate_the_ability() {
    let mut state = game();
    let (_, bolt) = q_finds(&mut state, BOLT);
    in_hand(&mut state, BOB, "Plains");
    bobs_turn(&mut state);

    assert!(activate_ability(&mut state, BOB, bolt, GRANTED, vec![], &[]).is_err());
}

// CR 400.7
#[test]
fn the_card_loses_the_ability_when_it_leaves_exile_and_comes_back() {
    let mut state = game();
    let (_, bolt) = q_finds(&mut state, BOLT);
    in_hand(&mut state, ALICE, "Plains");

    state.move_object(bolt, ZoneType::Hand);
    state.move_object(bolt, ZoneType::Exile);

    assert_illegal(
        activate_ability(&mut state, ALICE, bolt, GRANTED, vec![], &[]),
        ACTIVATION_CONDITION_UNMET,
    );
}

#[test]
fn drannith_magistrate_of_an_opponent_stops_the_cast_of_the_copy() {
    let mut state = game();
    let (_, bolt) = q_finds(&mut state, BOLT);
    in_hand(&mut state, ALICE, "Plains");
    permanent(&mut state, BOB, "Drannith Magistrate");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    activate_granted(&mut state, bolt, "Plains");
    resolve(&mut state);
    yes(&mut state, ALICE);

    assert!(state.stack.is_empty());
    assert_eq!(pool(&state, ALICE, ManaType::Red), 1);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

#[test]
fn the_copy_of_a_removal_spell_asks_for_its_target() {
    let mut state = game();
    let (_, path) = q_finds(&mut state, "Path to Exile");
    in_hand(&mut state, ALICE, "Plains");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    activate_granted(&mut state, path, "Plains");
    resolve(&mut state);
    yes(&mut state, ALICE);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bears)]),
    );
    resolve(&mut state);
    no(&mut state, BOB);

    assert_eq!(zone_of(&state, bears), Some(ZoneType::Exile));
}
