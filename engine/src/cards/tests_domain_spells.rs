use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, in_library, object, permanent, resolve,
    ALICE, BOB,
};
use crate::engine::actions::pass_priority;
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const DENIAL: &str = "Stubborn Denial";

/// Alice casts Preordain and Bob answers with Stubborn Denial.
fn deny_preordain(state: &mut GameState) -> ObjectId {
    let preordain = in_hand(state, ALICE, "Preordain");
    let denial = in_hand(state, BOB, DENIAL);
    add_mana(state, ALICE, ManaType::Blue, 1);
    add_mana(state, BOB, ManaType::Blue, 1);
    cast(state, ALICE, preordain, vec![]).unwrap();
    pass_priority(state, ALICE).unwrap();
    cast(state, BOB, denial, vec![object(preordain)]).unwrap();
    resolve(state);
    preordain
}

#[test]
fn stubborn_denial_counters_a_spell_whose_controller_cannot_pay_one() {
    let mut state = game();
    let preordain = deny_preordain(&mut state);
    settle(&mut state);
    assert!(graveyard(&state, ALICE).contains(&preordain));
    assert!(hand(&state, ALICE).is_empty());
}

#[test]
fn stubborn_denial_does_not_counter_a_spell_whose_controller_pays_one() {
    let mut state = game();
    let top = in_library(&mut state, ALICE, &["Plains"])[0];
    permanent(&mut state, ALICE, "Island");
    deny_preordain(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    settle(&mut state);
    assert_eq!(hand(&state, ALICE), vec![top]);
}

// Ferocious: the spell is countered with no payment offered.
#[test]
fn stubborn_denial_counters_outright_with_a_creature_of_power_four() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Plains"]);
    permanent(&mut state, ALICE, "Island");
    permanent(&mut state, BOB, "Scion of Draco");
    let preordain = deny_preordain(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(graveyard(&state, ALICE).contains(&preordain));
    assert!(hand(&state, ALICE).is_empty());
}

#[test]
fn stubborn_denial_cannot_target_a_creature_spell() {
    let mut state = game();
    let bears = in_hand(&mut state, ALICE, "Grizzly Bears");
    let denial = in_hand(&mut state, BOB, DENIAL);
    add_mana(&mut state, ALICE, ManaType::Green, 2);
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast(&mut state, ALICE, bears, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    assert!(cast(&mut state, BOB, denial, vec![object(bears)]).is_err());
}
