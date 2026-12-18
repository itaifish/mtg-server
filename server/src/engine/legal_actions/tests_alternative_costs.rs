use super::{for_player, AlternativeWayCost, LegalAction};
use crate::cards::card_by_name;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{AlternativeCost, AlternativeCostKind, CastingRules};
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::phases_and_steps::Phase;
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::state::GameState;

pub(super) const ALICE: &str = "alice";
const BEARS: &str = "Grizzly Bears";
const CHEAP_DASH: u32 = 1;
const DEAR_DASH: u32 = 4;
/// CR 601.2f: Trinisphere raises a spell that costs less than three to three.
const TRINISPHERE_FLOOR: u32 = 3;

pub(super) fn main_phase() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    state
}

pub(super) fn generic(amount: u32) -> ManaCost {
    ManaCost {
        symbols: vec![ManaSymbol::Generic(amount)],
    }
}

pub(super) fn bears_with(alternative_costs: Vec<AlternativeCost>) -> CardDefinition {
    CardDefinition {
        casting: CastingRules {
            alternative_costs,
            ..Default::default()
        },
        ..card_by_name(BEARS).unwrap().clone()
    }
}

pub(super) fn in_hand(state: &mut GameState, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, ALICE, definition);
    state.player_zones.get_mut(ALICE).unwrap().hand.insert(id);
    id
}

pub(super) fn alternative_costs_of(
    state: &GameState,
    object_id: ObjectId,
) -> Option<Vec<AlternativeWayCost>> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id: id,
                alternative_costs,
                ..
            } if id == object_id => Some(alternative_costs),
            _ => None,
        })
}

fn dash(amount: u32) -> AlternativeWayCost {
    AlternativeWayCost {
        kind: AlternativeCostKind::Dash,
        mana_cost: generic(amount),
        description: None,
    }
}

// CR 118.9
#[test]
fn a_cast_action_lists_the_alternative_cost_with_its_mana_cost() {
    let mut state = main_phase();
    let bears = in_hand(
        &mut state,
        bears_with(vec![AlternativeCost::dash(generic(CHEAP_DASH))]),
    );

    assert_eq!(
        alternative_costs_of(&state, bears),
        Some(vec![dash(CHEAP_DASH)])
    );
}

#[test]
fn a_card_with_no_alternative_cost_lists_none() {
    let mut state = main_phase();
    let bears = in_hand(&mut state, bears_with(vec![]));

    assert_eq!(alternative_costs_of(&state, bears), Some(vec![]));
}

// CR 601.2f: the listed cost is the total cost after the cost floor.
#[test]
fn an_alternative_cost_is_raised_to_the_trinisphere_floor() {
    let mut state = main_phase();
    let trinisphere = add_object(
        &mut state,
        ALICE,
        card_by_name("Trinisphere").unwrap().clone(),
    );
    state.battlefield.insert(trinisphere);
    let bears = in_hand(
        &mut state,
        bears_with(vec![AlternativeCost::dash(generic(CHEAP_DASH))]),
    );

    let listed = alternative_costs_of(&state, bears).unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].kind, AlternativeCostKind::Dash);
    assert_eq!(listed[0].mana_cost.mana_value(), TRINISPHERE_FLOOR);
}

// CR 601.2b: a cast with a kind of cost pays the first cost of that kind.
#[test]
fn two_costs_of_one_kind_are_listed_once_with_the_first_cost() {
    let mut state = main_phase();
    let bears = in_hand(
        &mut state,
        bears_with(vec![
            AlternativeCost::dash(generic(CHEAP_DASH)),
            AlternativeCost::dash(generic(DEAR_DASH)),
        ]),
    );

    assert_eq!(
        alternative_costs_of(&state, bears),
        Some(vec![dash(CHEAP_DASH)])
    );
}

#[test]
fn an_alternative_cost_keeps_its_colored_mana() {
    let mut state = main_phase();
    let red = ManaCost {
        symbols: vec![
            ManaSymbol::Generic(CHEAP_DASH),
            ManaSymbol::Colored(Color::Red),
        ],
    };
    let bears = in_hand(
        &mut state,
        bears_with(vec![AlternativeCost::dash(red.clone())]),
    );

    let listed = alternative_costs_of(&state, bears).unwrap();

    assert_eq!(listed[0].mana_cost.symbol_strings(), red.symbol_strings());
}
