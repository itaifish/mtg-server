use super::tests_support::{cast, game, in_hand, in_library, ALICE};

const SUMMONER_S_PACT: &str = "Summoner's Pact";
const ELVES: &str = "Llanowar Elves";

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
