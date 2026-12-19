//! The costs and descriptions of the legal actions as a player reads
//! them.

use mtg_engine::engine::actions::cast_spell_with;
use mtg_engine::engine::actions::tests_support::{
    in_hand, main_phase_game, on_battlefield, registered, ALICE,
};
use mtg_engine::engine::legal_actions::for_player;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::{legal_action_info_for, listed_symbols};

const MEDALLION: &str = "Ruby Medallion";
const RITUAL: &str = "Pyretic Ritual";
const SOLITUDE: &str = "Solitude";
const RING: &str = "Barbarian Ring";
const MOUNTAIN: &str = "Mountain";
const ONE_RED: u32 = 1;
const RED_SYMBOL: &str = "{R}";
const ZERO_SYMBOL: &str = "{0}";
const EVOKE_DESCRIPTION: &str = "Exile a white card from your hand";
const RING_DESCRIPTION: &str = "This permanent deals 1 damage to you";

fn actions(state: &GameState) -> Vec<api::LegalAction> {
    for_player(state, ALICE)
        .into_iter()
        .map(|action| legal_action_info_for(action, state, ALICE))
        .collect()
}

fn action_for(
    state: &GameState,
    action_type: api::LegalActionType,
    object_id: ObjectId,
) -> api::LegalAction {
    actions(state)
        .into_iter()
        .find(|action| {
            action.action_type == action_type && action.object_id == Some(object_id as i64)
        })
        .expect("the action")
}

/// Alice's Ruby Medallion makes her Pyretic Ritual cost {R}, and she has
/// one red mana.
fn ritual_under_medallion() -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, registered(MEDALLION));
    let ritual = in_hand(&mut state, ALICE, registered(RITUAL));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, ONE_RED);
    (state, ritual)
}

fn cast_paying(state: &mut GameState, ritual: ObjectId, payment: Vec<SymbolPayment>) {
    let request = CastRequest {
        object_id: ritual,
        payment: Some(payment),
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).unwrap();
}

fn red() -> SymbolPayment {
    SymbolPayment {
        paid_with: vec![ManaType::Red],
    }
}

fn no_mana() -> SymbolPayment {
    SymbolPayment { paid_with: vec![] }
}

// CR 118.7: the reduction lowers {1} to nothing.
#[test]
fn a_cost_reduced_to_one_red_is_listed_without_a_zero() {
    let (state, ritual) = ritual_under_medallion();

    let action = action_for(&state, api::LegalActionType::CastSpell, ritual);

    assert_eq!(action.mana_cost, Some(vec![RED_SYMBOL.to_string()]));
}

#[test]
fn a_payment_for_the_listed_cost_pays_for_the_spell() {
    let (mut state, ritual) = ritual_under_medallion();

    cast_paying(&mut state, ritual, vec![red()]);

    assert!(state.stack.contains(&ritual));
}

#[test]
fn a_payment_with_an_entry_for_the_zero_still_pays_for_the_spell() {
    let (mut state, ritual) = ritual_under_medallion();

    cast_paying(&mut state, ritual, vec![no_mana(), red()]);

    assert!(state.stack.contains(&ritual));
}

// CR 118.7: a mana cost reduced to nothing is {0}.
#[test]
fn a_cost_of_only_zero_is_listed_as_zero() {
    let cost = ManaCost {
        symbols: vec![ManaSymbol::Generic(0)],
    };

    assert_eq!(listed_symbols(&cost), vec![ZERO_SYMBOL.to_string()]);
}

#[test]
fn a_cost_with_no_mana_is_listed_empty() {
    let cost = ManaCost { symbols: vec![] };

    assert!(listed_symbols(&cost).is_empty());
}

// CR 702.74a
#[test]
fn solitudes_evoke_cost_describes_the_card_it_exiles() {
    let mut state = main_phase_game();
    let solitude = in_hand(&mut state, ALICE, registered(SOLITUDE));
    in_hand(&mut state, ALICE, registered(SOLITUDE));

    let action = action_for(&state, api::LegalActionType::CastSpell, solitude);

    let evoke = &action.alternative_costs.expect("the evoke cost")[0];
    assert_eq!(evoke.cast_way, api::CastWayEnum::Evoke);
    assert!(evoke.mana_cost.is_empty());
    assert_eq!(evoke.description.as_deref(), Some(EVOKE_DESCRIPTION));
}

// CR 605.1a: Barbarian Ring's mana ability deals 1 damage to its
// controller.
#[test]
fn barbarian_rings_mana_ability_describes_its_damage() {
    let mut state = main_phase_game();
    let ring = on_battlefield(&mut state, ALICE, registered(RING));

    let action = action_for(&state, api::LegalActionType::ActivateManaAbility, ring);

    assert_eq!(action.description.as_deref(), Some(RING_DESCRIPTION));
}

#[test]
fn a_mana_ability_that_only_adds_mana_has_no_description() {
    let mut state = main_phase_game();
    let mountain = on_battlefield(&mut state, ALICE, registered(MOUNTAIN));

    let action = action_for(&state, api::LegalActionType::ActivateManaAbility, mountain);

    assert_eq!(action.description, None);
}
