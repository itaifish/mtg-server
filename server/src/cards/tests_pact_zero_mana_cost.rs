use super::card_by_name;
use super::tests_support::{cast, game, in_hand, in_library, ALICE};

const SUMMONER_S_PACT: &str = "Summoner's Pact";
const PACT_OF_NEGATION: &str = "Pact of Negation";
const ELVES: &str = "Llanowar Elves";
const PRINTED_COST: &str = "{0}";

fn printed_cost(name: &str) -> String {
    card_by_name(name)
        .and_then(|card| card.mana_cost.as_ref().map(ToString::to_string))
        .unwrap_or_default()
}

// CR 202.1: the Pacts print a mana cost of {0}.
#[test]
fn the_pacts_store_the_printed_zero_mana_cost() {
    for name in [SUMMONER_S_PACT, PACT_OF_NEGATION] {
        assert_eq!(printed_cost(name), PRINTED_COST, "{name}");
    }
}

// CR 202.3
#[test]
fn summoners_pact_has_mana_value_zero_and_casts_with_no_mana() {
    let mut state = game();
    in_library(&mut state, ALICE, &[ELVES]);
    let pact = in_hand(&mut state, ALICE, SUMMONER_S_PACT);
    assert_eq!(state.mana_value(pact), 0);

    cast(&mut state, ALICE, pact, vec![]).unwrap();

    assert!(state.stack.contains(&pact));
    assert_eq!(state.mana_value(pact), 0);
}
