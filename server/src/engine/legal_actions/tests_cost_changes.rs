//! CR 601.2f: the cost a cast action lists after the cost changes that
//! depend on the targets, a cost floor and a forbidden mana value.

use super::{for_player, LegalAction, TargetedCost};
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield, ALICE, BOB};
use crate::engine::actions::{cast_spell_with, pass_priority};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::continuous::chosen_number_counter;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const DISPUTE: &str = "Mystical Dispute";
const BLUE_SPELL: &str = "Preordain";
const WHITE_SPELL: &str = "Silence";
const FULL_COST: [&str; 2] = ["{2}", "{U}"];
/// CR 118.7c: the generic symbol keeps its place at zero.
const REDUCED_COST: [&str; 2] = ["{0}", "{U}"];
const DISPUTE_MANA_VALUE: u32 = 3;
const REDUCED_MANA_PAID: u32 = 1;
/// Trinisphere: a spell costs at least this much mana.
const FLOOR: u32 = 3;

fn card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    in_hand(state, owner, card_by_name(name).unwrap().clone())
}

fn permanent(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    on_battlefield(state, owner, card_by_name(name).unwrap().clone())
}

/// Alice casts the spell from her mana pool and keeps priority. The pool
/// has enough for a cost floor.
fn alice_casts(state: &mut GameState, name: &str, mana: ManaType) -> ObjectId {
    let spell = card(state, ALICE, name);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(mana, FLOOR);
    let request = CastRequest {
        object_id: spell,
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).unwrap();
    spell
}

fn listed_cost(state: &GameState, object_id: ObjectId) -> Option<Vec<String>> {
    for_player(state, BOB)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id: id,
                mana_cost,
                ..
            } if id == object_id => Some(mana_cost.symbol_strings()),
            _ => None,
        })
}

/// The lower cost that Bob's cast action for the object carries.
fn targeted(state: &GameState, object_id: ObjectId) -> Option<(Vec<String>, Vec<SpellTarget>)> {
    for_player(state, BOB)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id: id,
                targeted_cost,
                ..
            } if id == object_id => targeted_cost,
            _ => None,
        })
        .map(|TargetedCost { mana_cost, targets }| (mana_cost.symbol_strings(), targets))
}

fn strings(symbols: &[&str]) -> Vec<String> {
    symbols.iter().map(ToString::to_string).collect()
}

#[test]
fn a_spell_that_costs_less_for_every_legal_target_lists_the_lower_cost() {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    alice_casts(&mut state, BLUE_SPELL, ManaType::Blue);
    pass_priority(&mut state, ALICE).unwrap();

    assert_eq!(listed_cost(&state, dispute), Some(strings(&REDUCED_COST)));
    assert_eq!(targeted(&state, dispute), None);
}

#[test]
fn a_spell_that_costs_less_for_no_legal_target_lists_the_full_cost() {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    alice_casts(&mut state, WHITE_SPELL, ManaType::White);
    pass_priority(&mut state, ALICE).unwrap();

    assert_eq!(listed_cost(&state, dispute), Some(strings(&FULL_COST)));
    assert_eq!(targeted(&state, dispute), None);
}

#[test]
fn a_spell_that_costs_less_for_some_legal_targets_lists_both_costs() {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    let blue = alice_casts(&mut state, BLUE_SPELL, ManaType::Blue);
    alice_casts(&mut state, WHITE_SPELL, ManaType::White);
    pass_priority(&mut state, ALICE).unwrap();

    assert_eq!(listed_cost(&state, dispute), Some(strings(&FULL_COST)));
    assert_eq!(
        targeted(&state, dispute),
        Some((strings(&REDUCED_COST), vec![SpellTarget::Object(blue)]))
    );
}

// CR 601.2f: Trinisphere applies after the reduction, so the blue target
// no longer changes what the spell costs.
#[test]
fn a_cost_floor_applies_after_a_reduction_for_the_targets() {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    permanent(&mut state, ALICE, "Trinisphere");
    alice_casts(&mut state, BLUE_SPELL, ManaType::Blue);
    alice_casts(&mut state, WHITE_SPELL, ManaType::White);
    pass_priority(&mut state, ALICE).unwrap();

    assert_eq!(listed_cost(&state, dispute), Some(strings(&FULL_COST)));
    assert_eq!(targeted(&state, dispute), None);
}

// CR 202.3: the mana value comes from the mana cost, not from what is
// paid, so a chosen number forbids the spell by its printed cost.
#[test]
fn a_forbidden_mana_value_ignores_a_cost_reduction() {
    for (chosen, is_listed) in [(DISPUTE_MANA_VALUE, false), (REDUCED_MANA_PAID, true)] {
        let mut state = main_phase_game();
        let dispute = card(&mut state, BOB, DISPUTE);
        alice_casts(&mut state, BLUE_SPELL, ManaType::Blue);
        pass_priority(&mut state, ALICE).unwrap();
        let prelate = permanent(&mut state, ALICE, "Sanctum Prelate");
        state
            .objects
            .get_mut(&prelate)
            .unwrap()
            .add_counters(chosen_number_counter(chosen), 1);

        let listed = listed_cost(&state, dispute);

        assert_eq!(listed.is_some(), is_listed, "chosen number {chosen}");
    }
}
