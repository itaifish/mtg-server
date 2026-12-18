use super::tests_allosaurus_support::{choose_objects, offered};
use super::tests_support::{
    add_mana, cast, game, graveyard, in_graveyard, in_hand, life, permanent, player, resolve,
    ALICE, BOB,
};
use super::tests_valakut_support::{FOREST, MOUNTAIN, STARTING_LIFE};
use crate::engine::actions::activate_ability;
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const WRENN: &str = "Wrenn and Six";
const BOLT: &str = "Lightning Bolt";
const BEARS: &str = "Grizzly Bears";
const WRENN_ULTIMATE: usize = 2;
const LOYALTY_TO_ULTIMATE: u32 = 4;
const BOLT_DAMAGE: i32 = 3;

/// Alice casts Wrenn and Six, raises it to 7 loyalty and gets the emblem.
pub(super) fn alice_has_the_emblem(state: &mut GameState) {
    let wrenn = in_hand(state, ALICE, WRENN);
    add_mana(state, ALICE, ManaType::Red, 1);
    add_mana(state, ALICE, ManaType::Green, 1);
    cast(state, ALICE, wrenn, vec![]).unwrap();
    resolve(state);
    state
        .objects
        .get_mut(&wrenn)
        .unwrap()
        .add_counters(CounterType::Loyalty, LOYALTY_TO_ULTIMATE);
    activate_ability(state, ALICE, wrenn, WRENN_ULTIMATE, vec![], &[]).unwrap();
    resolve(state);
}

fn bolt_in_graveyard(state: &mut GameState) -> ObjectId {
    let bolt = in_graveyard(state, ALICE, BOLT);
    add_mana(state, ALICE, ManaType::Red, 1);
    bolt
}

// CR 702.81a: the emblem lets Alice cast an instant from her graveyard by
// discarding a land card, and the spell goes back to the graveyard.
#[test]
fn the_wrenn_and_six_emblem_gives_retrace_for_a_discarded_land_card() {
    let mut state = game();
    alice_has_the_emblem(&mut state);
    let bolt = bolt_in_graveyard(&mut state);
    let mountain = in_hand(&mut state, ALICE, MOUNTAIN);
    in_hand(&mut state, ALICE, BEARS);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    assert_eq!(offered(&state), vec![mountain]);
    choose_objects(&mut state, ALICE, &[mountain]);
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - BOLT_DAMAGE);
    assert!(graveyard(&state, ALICE).contains(&bolt));
    assert!(graveyard(&state, ALICE).contains(&mountain));
}

#[test]
fn retrace_needs_a_land_card_in_hand() {
    let mut state = game();
    alice_has_the_emblem(&mut state);
    let bolt = bolt_in_graveyard(&mut state);
    in_hand(&mut state, ALICE, BEARS);

    assert!(cast(&mut state, ALICE, bolt, vec![player(BOB)]).is_err());
}

#[test]
fn an_instant_in_the_graveyard_cannot_be_cast_without_the_emblem() {
    let mut state = game();
    permanent(&mut state, ALICE, FOREST);
    let bolt = bolt_in_graveyard(&mut state);
    in_hand(&mut state, ALICE, MOUNTAIN);

    assert!(cast(&mut state, ALICE, bolt, vec![player(BOB)]).is_err());
}

// CR 114.4: the emblem gives retrace to its controller's cards only.
#[test]
fn the_emblem_does_not_give_retrace_to_the_opponent() {
    let mut state = game();
    alice_has_the_emblem(&mut state);
    let bolt = in_graveyard(&mut state, BOB, BOLT);
    in_hand(&mut state, BOB, MOUNTAIN);

    assert!(!state.has_retrace(BOB, bolt));
}
