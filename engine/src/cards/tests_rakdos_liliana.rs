use super::tests_affinity_support::{is_on_battlefield, resolve_all};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, object, permanent, player, resolve,
    ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const PLUS_ONE: usize = 0;
const MINUS_TWO: usize = 1;
const MINUS_SIX: usize = 2;

fn liliana(state: &mut GameState, loyalty: u32) -> ObjectId {
    let liliana = in_hand(state, ALICE, "Liliana of the Veil");
    add_mana(state, ALICE, ManaType::Black, 3);
    cast(state, ALICE, liliana, vec![]).unwrap();
    resolve(state);
    state.objects.get_mut(&liliana).unwrap().loyalty_counters = loyalty;
    liliana
}

#[test]
fn liliana_plus_one_makes_each_player_discard() {
    let mut state = game();
    let liliana = liliana(&mut state, 3);
    let alice_card = in_hand(&mut state, ALICE, "Lightning Bolt");
    let bob_card = in_hand(&mut state, BOB, "Lightning Bolt");

    activate_ability(&mut state, ALICE, liliana, PLUS_ONE, vec![], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![alice_card]);
    assert_eq!(graveyard(&state, BOB), vec![bob_card]);
}

#[test]
fn liliana_minus_two_makes_the_target_player_sacrifice_a_creature() {
    let mut state = game();
    let liliana = liliana(&mut state, 3);
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    permanent(&mut state, BOB, "Swamp");

    activate_ability(
        &mut state,
        ALICE,
        liliana,
        MINUS_TWO,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    resolve_all(&mut state);

    assert!(!is_on_battlefield(&state, bears));
    assert!(graveyard(&state, BOB).contains(&bears));
}

// The controller divides the permanents, and the target player chooses.
#[test]
fn liliana_minus_six_splits_permanents_into_two_piles() {
    let mut state = game();
    let liliana = liliana(&mut state, 6);
    let first = permanent(&mut state, BOB, "Grizzly Bears");
    let second = permanent(&mut state, BOB, "Seasoned Pyromancer");
    let third = permanent(&mut state, BOB, "Swamp");
    add_mana(&mut state, ALICE, ManaType::Black, 3);

    activate_ability(
        &mut state,
        ALICE,
        liliana,
        MINUS_SIX,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    resolve(&mut state);
    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, ALICE);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(first), object(second)]),
    );

    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, BOB);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![1]));

    assert!(is_on_battlefield(&state, first));
    assert!(is_on_battlefield(&state, second));
    assert!(!is_on_battlefield(&state, third));
    assert!(graveyard(&state, BOB).contains(&third));
    assert!(hand(&state, BOB).is_empty());
}

#[test]
fn liliana_minus_six_allows_an_empty_first_pile() {
    let mut state = game();
    let liliana = liliana(&mut state, 6);
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    permanent(&mut state, BOB, "Swamp");
    add_mana(&mut state, ALICE, ManaType::Black, 3);

    activate_ability(
        &mut state,
        ALICE,
        liliana,
        MINUS_SIX,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![0]));

    assert!(is_on_battlefield(&state, bears));
}
