use super::tests_alternative_costs::{alternative_costs_of, main_phase, ALICE};
use super::AlternativeWayCost;
use crate::cards::card_by_name;
use crate::game::card::ObjectId;
use crate::game::casting::AlternativeCostKind;
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::stack::StackEntry;
use crate::game::state::tests_helper::add_object;
use crate::game::state::GameState;

const PAST_IN_FLAMES: &str = "Past in Flames";
const GRAPESHOT: &str = "Grapeshot";
const FLASHBACK_GENERIC: u32 = 4;
const BOB: &str = "bob";

fn in_graveyard(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let id = add_object(state, owner, card_by_name(name).unwrap().clone());
    state
        .player_zones
        .get_mut(owner)
        .unwrap()
        .graveyard
        .push(id);
    id
}

fn past_in_flames_flashback() -> AlternativeWayCost {
    AlternativeWayCost {
        kind: AlternativeCostKind::Flashback,
        mana_cost: ManaCost {
            symbols: vec![
                ManaSymbol::Generic(FLASHBACK_GENERIC),
                ManaSymbol::Colored(Color::Red),
            ],
        },
        description: None,
    }
}

// CR 702.34a: flashback lets the owner cast the card from a graveyard for
// its flashback cost.
#[test]
fn a_flashback_card_in_the_graveyard_is_listed_with_its_flashback_cost() {
    let mut state = main_phase();
    let past = in_graveyard(&mut state, ALICE, PAST_IN_FLAMES);

    assert_eq!(
        alternative_costs_of(&state, past),
        Some(vec![past_in_flames_flashback()])
    );
}

#[test]
fn a_card_with_no_flashback_in_the_graveyard_is_not_listed() {
    let mut state = main_phase();
    let grapeshot = in_graveyard(&mut state, ALICE, GRAPESHOT);

    assert_eq!(alternative_costs_of(&state, grapeshot), None);
}

// CR 702.34a: only the owner may cast the card with flashback.
#[test]
fn a_flashback_card_in_the_graveyard_of_an_opponent_is_not_listed() {
    let mut state = main_phase();
    let past = in_graveyard(&mut state, BOB, PAST_IN_FLAMES);

    assert_eq!(alternative_costs_of(&state, past), None);
}

// CR 307.1: casting a sorcery with flashback keeps the timing of a sorcery.
#[test]
fn a_sorcery_with_flashback_is_not_listed_while_the_stack_is_not_empty() {
    let mut state = main_phase();
    let past = in_graveyard(&mut state, ALICE, PAST_IN_FLAMES);
    let spell = add_object(&mut state, ALICE, card_by_name(GRAPESHOT).unwrap().clone());
    state.stack.push(StackEntry::spell(spell, ALICE, vec![], 0));

    assert_eq!(alternative_costs_of(&state, past), None);
}
