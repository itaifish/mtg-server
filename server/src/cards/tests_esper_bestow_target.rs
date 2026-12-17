use super::tests_affinity_support::cast_way;
use super::tests_esper_support::{alice_has_priority, bobs_turn};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, in_graveyard, in_hand, object, permanent,
    tokens_named, ALICE, BOB,
};
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::CastWay;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const PHOENIX: &str = "Detective's Phoenix";
const SERENADE: &str = "Strix Serenade";
const FORCE: &str = "Force of Negation";
const BEARS: &str = "Grizzly Bears";
const BIRD: &str = "Bird";
const AURA: &str = "Aura";
const BESTOW_FROM_HAND: CastWay = CastWay::Alternative(0);
const EVIDENCE_SIX: [&str; 2] = ["Seasoned Pyromancer", "Seasoned Pyromancer"];
const PHOENIX_COST_RED: u32 = 3;
const FORCE_COST_BLUE: u32 = 3;

fn bob_casts_phoenix_bestowed(state: &mut GameState) -> ObjectId {
    let phoenix = in_hand(state, BOB, PHOENIX);
    let evidence: Vec<_> = EVIDENCE_SIX
        .iter()
        .map(|name| object(in_graveyard(state, BOB, name)))
        .collect();
    let bears = permanent(state, BOB, BEARS);
    add_mana(state, BOB, ManaType::Red, 1);
    bobs_turn(state);
    cast_way(state, BOB, phoenix, BESTOW_FROM_HAND, vec![object(bears)]);
    answer(state, BOB, DecisionAnswer::Objects(evidence));
    alice_has_priority(state);
    phoenix
}

fn bob_casts_phoenix_as_a_creature(state: &mut GameState) -> ObjectId {
    let phoenix = in_hand(state, BOB, PHOENIX);
    add_mana(state, BOB, ManaType::Red, PHOENIX_COST_RED);
    bobs_turn(state);
    cast(state, BOB, phoenix, vec![]).unwrap();
    alice_has_priority(state);
    phoenix
}

fn alice_casts_serenade(state: &mut GameState, target: ObjectId) -> Result<ObjectId, ActionError> {
    let serenade = in_hand(state, ALICE, SERENADE);
    add_mana(state, ALICE, ManaType::Blue, 1);
    cast(state, ALICE, serenade, vec![object(target)]).map(|_| serenade)
}

fn alice_casts_force(state: &mut GameState, target: ObjectId) -> Result<ObjectId, ActionError> {
    let force = in_hand(state, ALICE, FORCE);
    add_mana(state, ALICE, ManaType::Blue, FORCE_COST_BLUE);
    cast(state, ALICE, force, vec![object(target)]).map(|_| force)
}

// CR 702.103b
#[test]
fn a_bestowed_phoenix_on_the_stack_is_an_aura_enchantment_spell() {
    let mut state = game();
    let phoenix = bob_casts_phoenix_bestowed(&mut state);

    assert!(state.stack.contains(&phoenix));
    let effective = state.effective_card(phoenix).unwrap();
    assert_eq!(effective.card_types, vec![CardType::Enchantment]);
    assert_eq!(effective.subtypes, vec![AURA.to_string()]);
}

#[test]
fn strix_serenade_cannot_target_a_bestowed_phoenix() {
    let mut state = game();
    let phoenix = bob_casts_phoenix_bestowed(&mut state);

    let result = alice_casts_serenade(&mut state, phoenix);

    assert!(result.is_err());
    assert_eq!(state.stack.len(), 1);
    assert!(state.stack.contains(&phoenix));
}

#[test]
fn force_of_negation_counters_a_bestowed_phoenix_and_exiles_it() {
    let mut state = game();
    let phoenix = bob_casts_phoenix_bestowed(&mut state);

    let force = alice_casts_force(&mut state, phoenix).unwrap();
    settle(&mut state);

    assert!(state.exile.contains(&phoenix));
    assert!(!state.battlefield.contains(&phoenix));
    assert_eq!(graveyard(&state, ALICE), vec![force]);
}

#[test]
fn strix_serenade_counters_a_phoenix_cast_as_a_creature() {
    let mut state = game();
    let phoenix = bob_casts_phoenix_as_a_creature(&mut state);
    let effective = state.effective_card(phoenix).unwrap();
    assert!(effective.card_types.contains(&CardType::Creature));

    alice_casts_serenade(&mut state, phoenix).unwrap();
    settle(&mut state);

    assert_eq!(graveyard(&state, BOB), vec![phoenix]);
    assert_eq!(tokens_named(&state, BIRD).len(), 1);
}

#[test]
fn force_of_negation_cannot_target_a_phoenix_cast_as_a_creature() {
    let mut state = game();
    let phoenix = bob_casts_phoenix_as_a_creature(&mut state);

    let result = alice_casts_force(&mut state, phoenix);

    assert!(result.is_err());
    assert_eq!(state.stack.len(), 1);
}
