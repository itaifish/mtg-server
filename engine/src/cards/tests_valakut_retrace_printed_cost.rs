use super::tests_allosaurus_support::{choose_objects, offered};
use super::tests_support::{add_mana, game, graveyard, hand, in_graveyard, in_hand, ALICE};
use super::tests_valakut_retrace::alice_has_the_emblem;
use super::tests_valakut_support::MOUNTAIN;
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::legality::castable_ways;
use crate::game::card::ObjectId;
use crate::game::casting::{AlternativeCostKind, CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::state::GameState;

/// {W}{U}, flashback {1}{W}{U}.
const MENDING: &str = "Faithful Mending";
const FLASHBACK: CastWay = CastWay::Alternative(0);
const RETRACE: CastWay = CastWay::Normal;

/// Alice has the emblem, Faithful Mending in her graveyard, and mana for
/// its flashback cost in her pool.
fn mending_in_graveyard(state: &mut GameState) -> ObjectId {
    alice_has_the_emblem(state);
    let mending = in_graveyard(state, ALICE, MENDING);
    add_mana(state, ALICE, ManaType::White, 1);
    add_mana(state, ALICE, ManaType::Blue, 1);
    add_mana(state, ALICE, ManaType::Colorless, 1);
    mending
}

fn cast_mending(state: &mut GameState, mending: ObjectId, way: CastWay) {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: mending,
            targets: Some(vec![]),
            way: Some(way),
            ..Default::default()
        },
    )
    .unwrap();
}

// CR 702.81a, 702.34a: retrace and flashback are two ways to cast the card
// from the graveyard, and the player picks one.
#[test]
fn a_flashback_card_can_be_cast_by_retrace_or_by_flashback() {
    let mut state = game();
    let mending = mending_in_graveyard(&mut state);
    in_hand(&mut state, ALICE, MOUNTAIN);

    let ways = castable_ways(&state, ALICE, mending).unwrap();

    assert_eq!(ways, vec![RETRACE, FLASHBACK]);
}

// CR 702.81a: the retrace cast pays the mana cost and discards a land card.
#[test]
fn the_retrace_cast_of_a_flashback_card_discards_a_land_card() {
    let mut state = game();
    let mending = mending_in_graveyard(&mut state);
    let mountain = in_hand(&mut state, ALICE, MOUNTAIN);

    cast_mending(&mut state, mending, RETRACE);
    assert_eq!(offered(&state), vec![mountain]);
    choose_objects(&mut state, ALICE, &[mountain]);

    assert!(state.stack.contains(&mending));
    assert!(graveyard(&state, ALICE).contains(&mountain));
    assert_eq!(state.cast_record(mending).unwrap().alternative, None);
}

// CR 702.34a: the flashback cast pays the flashback cost and discards
// nothing.
#[test]
fn the_flashback_cast_under_the_emblem_discards_nothing() {
    let mut state = game();
    let mending = mending_in_graveyard(&mut state);
    let mountain = in_hand(&mut state, ALICE, MOUNTAIN);

    cast_mending(&mut state, mending, FLASHBACK);

    assert!(state.pending_decision.is_none());
    assert!(state.stack.contains(&mending));
    assert!(hand(&state, ALICE).contains(&mountain));
    assert_eq!(
        state.cast_record(mending).unwrap().alternative,
        Some(AlternativeCostKind::Flashback)
    );
}

// CR 702.81a: with no land card to discard, only flashback is left.
#[test]
fn without_a_land_card_only_flashback_is_offered() {
    let mut state = game();
    let mending = mending_in_graveyard(&mut state);

    let ways = castable_ways(&state, ALICE, mending).unwrap();

    assert_eq!(ways, vec![FLASHBACK]);
}
