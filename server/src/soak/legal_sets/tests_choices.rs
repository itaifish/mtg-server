use super::super::matchup::{Deck, Matchup};
use super::super::runner::{play_observed, Limits};
use super::super::style::Style;
use super::{check_state, Mismatch, Tally};
use crate::engine::actions::tests_support::{
    chosen, creature, land, main_phase_game, on_battlefield, pending_trigger, ALICE, BOB,
};
use crate::engine::triggers::process_pending_triggers;
use crate::game::card::ObjectId;
use crate::game::effect::{Effect, TargetKind};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState};

const CREATURES: u64 = 2;
/// A Pinnacle Affinity attacker with trample divides its damage between a
/// Ruby Storm blocker and the defending player at this step.
const TRAMPLE_SEED: u64 = 25;
const TRAMPLE_STEP: u32 = 773;

struct Waiting {
    state: GameState,
    land: ObjectId,
    creatures: [ObjectId; 2],
}

/// Alice's land has a triggered ability that taps target creature, and it
/// waits for her to choose one of Bob's two creatures.
fn waiting_for_a_target() -> Waiting {
    let mut state = main_phase_game();
    let land = on_battlefield(&mut state, ALICE, land());
    let creatures = [
        on_battlefield(&mut state, BOB, creature(1, 1)),
        on_battlefield(&mut state, BOB, creature(2, 2)),
    ];
    let effect = Effect::Tap {
        target: chosen(0, TargetKind::Creature),
    };
    state
        .pending_triggers
        .push(pending_trigger(land, ALICE, effect));
    process_pending_triggers(&mut state);
    Waiting {
        state,
        land,
        creatures,
    }
}

fn legal_mut(state: &mut GameState) -> &mut Vec<SpellTarget> {
    match &mut state.pending_decision.as_mut().unwrap().kind {
        DecisionKind::ChooseObjects { legal, .. } => legal,
        kind => panic!("not a choice of objects: {kind:?}"),
    }
}

fn mismatches(state: &GameState) -> Vec<Mismatch> {
    check_state(state, &mut Tally::default())
        .into_iter()
        .map(|found| found.mismatch)
        .collect()
}

#[test]
fn the_check_answers_a_trigger_target_choice_with_each_listed_creature() {
    let Waiting { state, .. } = waiting_for_a_target();
    let mut tally = Tally::default();

    let found = check_state(&state, &mut tally);

    assert_eq!(found, vec![]);
    assert_eq!(tally.choice_decisions, 1);
    assert_eq!(tally.listed_choices, CREATURES);
    assert!(tally.unlisted_choices > 0);
}

#[test]
fn the_check_reports_a_creature_that_the_choice_leaves_out() {
    let Waiting {
        mut state,
        creatures,
        ..
    } = waiting_for_a_target();
    legal_mut(&mut state).retain(|target| *target != SpellTarget::Object(creatures[1]));

    assert_eq!(mismatches(&state), vec![Mismatch::UnlistedChoiceLegal]);
}

#[test]
fn the_check_reports_a_listed_choice_that_the_answer_refuses() {
    let Waiting {
        mut state, land, ..
    } = waiting_for_a_target();
    legal_mut(&mut state).push(SpellTarget::Object(land));

    assert_eq!(mismatches(&state), vec![Mismatch::ListedChoiceRefused]);
}

/// CR 702.19b: the division of trample damage lists the defending player,
/// and no division of the 3 damage gives the blocker lethal damage and the
/// player some. The decision's bounds do not state that rule, so the check
/// counts the player as unsettled and reports nothing.
#[test]
fn a_trample_division_that_cannot_reach_the_player_is_unsettled() {
    let matchup = Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::RubyStorm,
    };
    let mut found = None;
    let mut observe = |state: &GameState, step: u32| {
        if step == TRAMPLE_STEP {
            let mut tally = Tally::default();
            found = Some(check_state(state, &mut tally));
            assert_eq!(tally.choice_decisions, 1);
            assert_eq!(tally.unsettled_choices, 1);
        }
    };

    play_observed(
        matchup,
        TRAMPLE_SEED,
        Style::Purposeful,
        Limits::default(),
        None,
        &mut observe,
    );

    assert_eq!(found, Some(vec![]));
}
