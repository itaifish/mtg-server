use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{
    creature, in_hand, land, main_phase_game, on_battlefield, pass_all, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{AnswerContinuation, DecisionAnswer, DecisionKind, GameState};

const CLEANUP: Phase = Phase::Ending(EndingStep::Cleanup);
const HAND_OVER_MAXIMUM: usize = 9;
const MAXIMUM_HAND_SIZE: usize = 7;
const EXCESS: u32 = 2;

/// Alice has `cards` in hand and is in her end step.
fn end_step_with_hand(state: &mut GameState, cards: usize) -> Vec<ObjectId> {
    state.phase = Phase::Ending(EndingStep::End);
    (0..cards).map(|_| in_hand(state, ALICE, land())).collect()
}

fn alice_hand(state: &GameState) -> Vec<ObjectId> {
    state.player_zones[ALICE].hand.iter().copied().collect()
}

#[test]
fn the_active_player_discards_down_to_the_maximum_hand_size() {
    let mut state = main_phase_game();
    let hand = end_step_with_hand(&mut state, HAND_OVER_MAXIMUM);
    let damaged = on_battlefield(&mut state, ALICE, creature(3, 3));
    state.objects.get_mut(&damaged).unwrap().damage_marked = 1;

    pass_all(&mut state).unwrap();

    // CR 514.1: the discard comes first, so the damage is still marked.
    assert_eq!(state.phase, CLEANUP);
    let decision = state.pending_decision.clone().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert!(matches!(
        decision.continuation.answer,
        AnswerContinuation::CleanupDiscard
    ));
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseObjects { min: EXCESS, max: EXCESS, ref legal, .. }
            if legal.len() == HAND_OVER_MAXIMUM
    ));
    assert_eq!(state.objects[&damaged].damage_marked, 1);

    let discarded: Vec<SpellTarget> = hand[..EXCESS as usize]
        .iter()
        .copied()
        .map(SpellTarget::Object)
        .collect();
    assert!(resolve_choice(&mut state, BOB, DecisionAnswer::Objects(discarded.clone())).is_err());
    assert!(resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![discarded[0].clone()])
    )
    .is_err());
    resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(discarded)).unwrap();

    // CR 514.2, 514.3a: damage is removed and the turn ends.
    assert_eq!(alice_hand(&state).len(), MAXIMUM_HAND_SIZE);
    assert_eq!(state.player_zones[ALICE].graveyard, hand[..EXCESS as usize]);
    assert_eq!(state.objects[&damaged].damage_marked, 0);
    assert_eq!(state.active_player().id, BOB);
}

#[test]
fn a_hand_at_the_maximum_size_needs_no_discard() {
    let mut state = main_phase_game();
    end_step_with_hand(&mut state, MAXIMUM_HAND_SIZE);

    pass_all(&mut state).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.active_player().id, BOB);
}

#[test]
fn a_player_with_no_maximum_hand_size_keeps_every_card() {
    let mut state = main_phase_game();
    end_step_with_hand(&mut state, HAND_OVER_MAXIMUM);
    state.get_player_mut(ALICE).unwrap().maximum_hand_size = None;

    pass_all(&mut state).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(alice_hand(&state).len(), HAND_OVER_MAXIMUM);
    assert_eq!(state.active_player().id, BOB);
}

#[test]
fn a_state_based_action_in_cleanup_gives_priority_and_another_cleanup_follows() {
    let mut state = main_phase_game();
    end_step_with_hand(&mut state, 0);
    let pumped = on_battlefield(&mut state, ALICE, creature(0, 0));
    state.add_continuous_effect(ContinuousEffect::new(
        pumped,
        Layer::PowerToughnessC,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(pumped),
        Modification::ModifyPT {
            power: 1,
            toughness: 1,
        },
    ));

    pass_all(&mut state).unwrap();

    // CR 514.2 ends the effect, and CR 704.5f puts the 0/0 into the
    // graveyard. CR 514.3a: so the active player gets priority.
    assert_eq!(state.phase, CLEANUP);
    assert_eq!(state.priority_player().id, ALICE);
    assert_eq!(state.player_zones[ALICE].graveyard, [pumped]);

    pass_all(&mut state).unwrap();

    assert_eq!(state.active_player().id, BOB);
}
