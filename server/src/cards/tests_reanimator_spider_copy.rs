//! CR 707.2, 707.9b: Superior Spider-Man as a copy has the copied card's
//! abilities and supertypes.

use super::tests_living_end_support::{choose_named, resolve_top};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, cast, game, hand, in_graveyard, in_hand, in_library, ALICE, BOB,
};
use crate::engine::actions::check_state_and_triggers;
use crate::engine::actions::tests_support::keep_trigger_order;
use crate::game::card::{ObjectId, Supertype};
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const SPIDER_MAN: &str = "Superior Spider-Man";
const FALLAJI: &str = "Fallaji Archaeologist";
const ATRAXA: &str = "Atraxa, Grand Unifier";

/// Casts Superior Spider-Man and has it enter as a copy of `copied`.
fn spider_man_copying(state: &mut GameState, copied: &str) -> ObjectId {
    let spider = in_hand(state, ALICE, SPIDER_MAN);
    add_mana(state, ALICE, ManaType::Blue, 1);
    add_mana(state, ALICE, ManaType::Black, 3);
    cast(state, ALICE, spider, vec![]).unwrap();
    resolve_top(state);
    choose_named(state, ALICE, copied);
    check_state_and_triggers(state);
    spider
}

fn is_legendary(state: &GameState, object_id: ObjectId) -> bool {
    state
        .effective_card(object_id)
        .unwrap()
        .supertypes
        .contains(&Supertype::Legendary)
}

#[test]
fn a_copy_of_fallaji_archaeologist_mills_three_and_keeps_a_card() {
    let mut state = game();
    in_graveyard(&mut state, BOB, FALLAJI);
    let milled = in_library(
        &mut state,
        ALICE,
        &["Thoughtseize", "Griselbrand", "Plains"],
    );
    spider_man_copying(&mut state, FALLAJI);
    keep_trigger_order(&mut state);
    while state.pending_decision.is_none() {
        resolve_top(&mut state);
    }
    choose_named(&mut state, ALICE, "Thoughtseize");
    settle(&mut state);

    assert!(hand(&state, ALICE).contains(&milled[0]));
}

#[test]
fn a_copy_of_a_nonlegendary_creature_is_not_legendary() {
    let mut state = game();
    in_graveyard(&mut state, BOB, FALLAJI);
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains"]);
    let spider = spider_man_copying(&mut state, FALLAJI);

    assert!(!is_legendary(&state, spider));
}

#[test]
fn a_copy_of_a_legendary_creature_is_legendary() {
    let mut state = game();
    in_graveyard(&mut state, BOB, ATRAXA);
    let spider = spider_man_copying(&mut state, ATRAXA);

    assert!(is_legendary(&state, spider));
}
