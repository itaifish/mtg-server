//! CR 514.1: a cleanup discard that a replacement choice holds up.

use crate::engine::actions::resolve_choice;
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::{add_creature, add_redirect, add_to_hand, two_player_game};
use crate::game::state::{AnswerContinuation, DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const CARD: &str = "Mountain";
const MAXIMUM_HAND_SIZE: usize = 7;
const DAMAGE: u32 = 1;
const FIRST_TURN: u32 = 1;
const EXILE_LABEL: &str = "exile";

struct Cleanup {
    state: GameState,
    hand: Vec<ObjectId>,
    damaged: ObjectId,
}

/// Alice's cleanup step with `over` cards more than her maximum hand size
/// and a damaged creature.
fn cleanup_with_cards_over(over: usize, prepare: fn(&mut GameState)) -> Cleanup {
    let mut state = two_player_game();
    prepare(&mut state);
    let hand = (0..MAXIMUM_HAND_SIZE + over)
        .map(|_| add_to_hand(&mut state, CARD, ALICE))
        .collect();
    let damaged = add_creature(&mut state, ALICE, 2, 2);
    state.objects.get_mut(&damaged).unwrap().damage_marked = DAMAGE;
    state.phase = Phase::Ending(EndingStep::End);
    state.advance_phase();
    Cleanup {
        state,
        hand,
        damaged,
    }
}

fn no_replacements(_state: &mut GameState) {}

/// Two effects replace a move to the graveyard and name different zones.
fn graveyard_choice(state: &mut GameState) {
    add_redirect(state, BOB, ZoneType::Graveyard, ZoneType::Exile);
    add_redirect(state, BOB, ZoneType::Graveyard, ZoneType::Library);
}

fn discard(state: &mut GameState, cards: &[ObjectId]) {
    let cards = cards.iter().copied().map(SpellTarget::Object).collect();
    resolve_choice(state, ALICE, DecisionAnswer::Objects(cards)).unwrap();
}

fn asks_for_a_replacement(state: &GameState, object_id: ObjectId) -> bool {
    state.pending_decision.as_ref().is_some_and(|decision| {
        decision.player_id == ALICE
            && matches!(
                &decision.continuation.answer,
                AnswerContinuation::ZoneReplacement { change, .. } if change.object_id == object_id
            )
    })
}

fn choose_exile(state: &mut GameState) {
    let decision = state.pending_decision.as_ref().expect("a decision");
    let DecisionKind::ChooseMode { options, .. } = &decision.kind else {
        panic!("not a choice of a replacement: {:?}", decision.kind);
    };
    let exile = options
        .iter()
        .position(|option| option.contains(EXILE_LABEL))
        .expect("an option that exiles");
    let exile = u32::try_from(exile).unwrap();
    resolve_choice(state, ALICE, DecisionAnswer::Modes(vec![exile])).unwrap();
}

fn damage(state: &GameState, object_id: ObjectId) -> u32 {
    state.objects[&object_id].damage_marked
}

#[test]
fn a_discard_without_a_choice_ends_the_cleanup_step() {
    let Cleanup {
        mut state,
        hand,
        damaged,
    } = cleanup_with_cards_over(1, no_replacements);

    discard(&mut state, &hand[..1]);

    assert_eq!(state.player_zones[ALICE].graveyard, [hand[0]]);
    assert_eq!(damage(&state, damaged), 0);
    assert_eq!(state.turn_number, FIRST_TURN + 1);
    assert!(state.pending_decision.is_none());
}

// CR 616.1: the owner of the discarded card chooses before the step goes
// on. CR 514.2 removes damage only after the discard.
#[test]
fn a_discard_that_waits_on_a_choice_asks_before_the_cleanup_step_goes_on() {
    let Cleanup {
        mut state,
        hand,
        damaged,
    } = cleanup_with_cards_over(1, graveyard_choice);

    discard(&mut state, &hand[..1]);

    assert!(asks_for_a_replacement(&state, hand[0]));
    assert!(state.is_in_hand(ALICE, hand[0]));
    assert_eq!(damage(&state, damaged), DAMAGE);
    assert_eq!(state.phase, Phase::Ending(EndingStep::Cleanup));
    assert_eq!(state.turn_number, FIRST_TURN);
}

// CR 514.2, 514.3a
#[test]
fn the_cleanup_step_goes_on_once_the_choice_is_made() {
    let Cleanup {
        mut state,
        hand,
        damaged,
    } = cleanup_with_cards_over(1, graveyard_choice);
    discard(&mut state, &hand[..1]);

    choose_exile(&mut state);

    assert!(state.exile.contains(&hand[0]));
    assert_eq!(damage(&state, damaged), 0);
    assert_eq!(state.turn_number, FIRST_TURN + 1);
    assert!(state.pending_decision.is_none());
}

#[test]
fn every_discard_that_waits_is_asked_before_the_cleanup_step_goes_on() {
    let Cleanup {
        mut state,
        hand,
        damaged,
    } = cleanup_with_cards_over(2, graveyard_choice);
    discard(&mut state, &hand[..2]);

    choose_exile(&mut state);

    assert!(asks_for_a_replacement(&state, hand[1]));
    assert_eq!(damage(&state, damaged), DAMAGE);
    assert_eq!(state.turn_number, FIRST_TURN);

    choose_exile(&mut state);

    assert!(state.exile.contains(&hand[0]) && state.exile.contains(&hand[1]));
    assert_eq!(damage(&state, damaged), 0);
    assert_eq!(state.turn_number, FIRST_TURN + 1);
}
