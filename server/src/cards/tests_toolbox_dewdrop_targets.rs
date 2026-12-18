use super::tests_affinity_support::is_on_battlefield;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, game, hand, in_graveyard, in_hand, in_library, object, ALICE, BOB,
};
use crate::engine::actions::legality::VARIABLE_TARGET_COUNT;
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const CURE: &str = "Dewdrop Cure";
const WOLF: &str = "Young Wolf";
const FAMILIAR: &str = "Cauldron Familiar";
const SAMWISE: &str = "Samwise Gamgee";
const FOREST: &str = "Forest";
const GIFT: u32 = 0;
/// {2}{W}.
const CURE_MANA: u32 = 3;
const NOT_CAST: &str = "Alice's spell was not cast: the targets must be different, and no fewer and no more than it takes";

/// Alice has Dewdrop Cure in hand, the mana for it, and three creature
/// cards with mana value 2 or less in her graveyard.
fn cure_and_three_cards(state: &mut GameState) -> (ObjectId, [ObjectId; 3]) {
    let cure = in_hand(state, ALICE, CURE);
    let cards = [
        in_graveyard(state, ALICE, WOLF),
        in_graveyard(state, ALICE, FAMILIAR),
        in_graveyard(state, ALICE, SAMWISE),
    ];
    add_mana(state, ALICE, ManaType::White, CURE_MANA);
    (cure, cards)
}

fn cast_cure(
    state: &mut GameState,
    cure: ObjectId,
    targets: &[ObjectId],
    optional_costs: Option<Vec<u32>>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: cure,
            targets: Some(targets.iter().copied().map(object).collect()),
            optional_costs,
            ..Default::default()
        },
    )
}

// CR 601.2c, 702.174m: the third target is chosen only if the gift was
// promised.
#[test]
fn dewdrop_cure_without_the_gift_refuses_a_third_target() {
    let mut state = game();
    let (cure, cards) = cure_and_three_cards(&mut state);

    let result = cast_cure(&mut state, cure, &cards, Some(vec![]));

    assert!(
        matches!(&result, Err(ActionError::Illegal(reason)) if reason == VARIABLE_TARGET_COUNT),
        "{result:?}"
    );
    assert!(state.is_in_hand(ALICE, cure));
    assert!(state.stack.is_empty());
}

// CR 601.2c: without the gift the spell still takes up to two targets.
#[test]
fn dewdrop_cure_without_the_gift_takes_two_targets() {
    let mut state = game();
    let (cure, cards) = cure_and_three_cards(&mut state);

    cast_cure(&mut state, cure, &cards[..2], Some(vec![])).unwrap();
    settle(&mut state);

    assert!(is_on_battlefield(&state, cards[0]) && is_on_battlefield(&state, cards[1]));
    assert!(!is_on_battlefield(&state, cards[2]));
}

// CR 702.174m: with the gift the spell takes the third target.
#[test]
fn dewdrop_cure_with_the_gift_takes_three_targets() {
    let mut state = game();
    let (cure, cards) = cure_and_three_cards(&mut state);
    let top = in_library(&mut state, BOB, &[FOREST])[0];

    cast_cure(&mut state, cure, &cards, Some(vec![GIFT])).unwrap();
    settle(&mut state);

    assert!(cards.iter().all(|card| is_on_battlefield(&state, *card)));
    assert_eq!(hand(&state, BOB), vec![top]);
}

// CR 601.2b, 601.2c: the gift is declined after three targets came with
// the cast, so the cast is undone and the card stays in the hand.
#[test]
fn declining_the_gift_after_naming_three_targets_undoes_the_cast() {
    let mut state = game();
    let (cure, cards) = cure_and_three_cards(&mut state);

    cast_cure(&mut state, cure, &cards, None).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![]));

    assert!(state.is_in_hand(ALICE, cure));
    assert!(state.stack.is_empty());
    let log: Vec<String> = state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect();
    assert!(log.iter().any(|entry| entry == NOT_CAST), "{log:?}");
}
