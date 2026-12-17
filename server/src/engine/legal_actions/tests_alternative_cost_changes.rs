//! CR 601.2f: an alternative cost is listed after the cost increases, the
//! reductions and the cost floor, the way it is charged.

use super::tests_alternative_costs::{
    alternative_costs_of, bears_with, generic, in_hand, main_phase, ALICE,
};
use crate::cards::card_by_name;
use crate::game::card::CardDefinition;
use crate::game::casting::{AlternativeCost, AlternativeCostKind, CastingRules};
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::state::tests_helper::add_object;
use crate::game::state::GameState;

/// An artifact with mana value 1.
const ARTIFACT: &str = "Amulet of Vigor";
/// Bob is the active player, so Alice can cast a pitch spell.
const BOB_INDEX: usize = 1;
const RED_DASH_GENERIC: u32 = 2;
const CHEAP_RED_DASH_GENERIC: u32 = 1;
const DELVE_DASH: u32 = 4;
const GRAVEYARD_CARDS: usize = 4;
/// CR 601.2f: Trinisphere raises a spell that costs less than three to three.
const TRINISPHERE_FLOOR: u32 = 3;

fn on_battlefield(state: &mut GameState, name: &str) {
    let id = add_object(state, ALICE, card_by_name(name).unwrap().clone());
    state.battlefield.insert(id);
}

fn red_dash(generic_part: u32) -> ManaCost {
    ManaCost {
        symbols: vec![
            ManaSymbol::Generic(generic_part),
            ManaSymbol::Colored(Color::Red),
        ],
    }
}

fn red_bears_with(alternative_costs: Vec<AlternativeCost>) -> CardDefinition {
    CardDefinition {
        colors: vec![Color::Red],
        ..bears_with(alternative_costs)
    }
}

fn listed(state: &GameState, definition: CardDefinition) -> Vec<String> {
    let mut state = state.clone();
    let card = in_hand(&mut state, definition);
    let costs = alternative_costs_of(&state, card).unwrap();
    assert_eq!(costs.len(), 1);
    costs[0].mana_cost.symbol_strings()
}

#[test]
fn ruby_medallion_lowers_a_red_dash_cost() {
    let mut state = main_phase();
    on_battlefield(&mut state, "Ruby Medallion");
    let bears = red_bears_with(vec![AlternativeCost::dash(red_dash(RED_DASH_GENERIC))]);

    assert_eq!(
        listed(&state, bears),
        red_dash(RED_DASH_GENERIC - 1).symbol_strings()
    );
}

#[test]
fn trinisphere_raises_a_dash_cost_that_ruby_medallion_lowered() {
    let mut state = main_phase();
    on_battlefield(&mut state, "Ruby Medallion");
    on_battlefield(&mut state, "Trinisphere");
    let bears = red_bears_with(vec![AlternativeCost::dash(red_dash(
        CHEAP_RED_DASH_GENERIC,
    ))]);

    assert_eq!(
        listed(&state, bears),
        red_dash(TRINISPHERE_FLOOR - 1).symbol_strings()
    );
}

// CR 702.41a, 118.7c: affinity takes off generic mana only.
#[test]
fn affinity_above_the_generic_part_leaves_the_colored_symbols() {
    let mut state = main_phase();
    for _ in 0..=RED_DASH_GENERIC {
        on_battlefield(&mut state, ARTIFACT);
    }
    let bears = CardDefinition {
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::dash(red_dash(RED_DASH_GENERIC))],
            ..CastingRules::affinity_for_artifacts()
        },
        ..red_bears_with(vec![])
    };

    assert_eq!(listed(&state, bears), red_dash(0).symbol_strings());
}

// CR 118.9: Force of Vigor's pitch cost has no mana, and the floor adds
// three generic mana to it.
#[test]
fn trinisphere_raises_a_pitch_cost_to_three() {
    let mut state = main_phase();
    state.active_player_index = BOB_INDEX;
    on_battlefield(&mut state, "Trinisphere");
    on_battlefield(&mut state, ARTIFACT);
    in_hand(&mut state, bears_with(vec![]));
    let force = in_hand(&mut state, card_by_name("Force of Vigor").unwrap().clone());

    let costs = alternative_costs_of(&state, force).unwrap();

    assert_eq!(costs.len(), 1);
    assert_eq!(costs[0].kind, AlternativeCostKind::Pitch);
    assert_eq!(
        costs[0].mana_cost.symbol_strings(),
        generic(TRINISPHERE_FLOOR).symbol_strings()
    );
}

// CR 702.66b: delve pays for the cost, so the listed cost is the full one.
#[test]
fn a_delve_card_lists_the_full_dash_cost() {
    let mut state = main_phase();
    for _ in 0..GRAVEYARD_CARDS {
        let card = add_object(
            &mut state,
            ALICE,
            card_by_name("Grizzly Bears").unwrap().clone(),
        );
        state
            .player_zones
            .get_mut(ALICE)
            .unwrap()
            .graveyard
            .push(card);
    }
    let bears = CardDefinition {
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::dash(generic(DELVE_DASH))],
            delve: true,
            ..Default::default()
        },
        ..bears_with(vec![])
    };

    assert_eq!(listed(&state, bears), generic(DELVE_DASH).symbol_strings());
}
