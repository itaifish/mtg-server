use super::tests_support::{
    creature, gain_life_trigger, main_phase_game, on_battlefield, ALICE, BOB,
};
use super::{concede, pass_priority, set_auto_pass};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::StackEntry;
use crate::game::state::tests_helper::stack_library;
use crate::game::state::{
    AnswerContinuation, AutoPassMode, Continuation, DecisionKind, PendingDecision, Player,
};

/// No creature has first strike, so the game skips this step (CR 510.4) and
/// a player who waits for it passes without end.
const STEP_NEVER_REACHED: Phase = Phase::Combat(CombatStep::FirstStrikeDamage);
const PASS_LIMIT: u64 = 1000;
const FIRST_TURN: u32 = 1;
const CAROL: &str = "carol";

#[test]
fn auto_pass_that_never_stops_ends_at_the_pass_limit() {
    let mut state = main_phase_game();
    // CR 704.5b: a player who has to draw from an empty library loses, so
    // this long auto-pass run needs cards to draw.
    let library = vec!["Plains"; 200];
    stack_library(&mut state, ALICE, &library);
    stack_library(&mut state, BOB, &library);
    // CR 514.1: a hand over the maximum hand size would stop the run for a
    // discard.
    for player in &mut state.players {
        player.maximum_hand_size = None;
    }

    // Bob has no mode yet, so Alice passes one time and stops.
    set_auto_pass(
        &mut state,
        ALICE,
        AutoPassMode::UntilPhase(STEP_NEVER_REACHED),
    )
    .unwrap();
    let passes_before = state.action_count;

    set_auto_pass(
        &mut state,
        BOB,
        AutoPassMode::UntilPhase(STEP_NEVER_REACHED),
    )
    .unwrap();

    assert_eq!(state.action_count - passes_before, PASS_LIMIT);
    assert!(state.turn_number > FIRST_TURN);
}

#[test]
fn auto_pass_waits_for_a_pending_choice() {
    let mut state = main_phase_game();
    state.pending_decision = Some(PendingDecision {
        player_id: BOB.into(),
        kind: DecisionKind::YesNo,
        prompt: String::new(),
        continuation: Continuation::after(AnswerContinuation::Continue),
    });

    set_auto_pass(
        &mut state,
        ALICE,
        AutoPassMode::UntilPhase(Phase::PostcombatMain),
    )
    .unwrap();

    assert_eq!(state.phase, Phase::PrecombatMain);
    assert_eq!(state.priority_player().id, ALICE);
    assert_eq!(state.action_count, 0);
}

#[test]
fn a_manual_pass_runs_the_auto_passes_of_the_next_player() {
    let mut state = main_phase_game();
    set_auto_pass(
        &mut state,
        BOB,
        AutoPassMode::UntilPhase(Phase::PostcombatMain),
    )
    .unwrap();

    pass_priority(&mut state, ALICE).unwrap();

    assert_eq!(
        state.phase,
        Phase::Combat(CombatStep::BeginningOfCombat),
        "Bob passes right after Alice, so the step ends"
    );
    assert_eq!(state.priority_player().id, ALICE);
}

#[test]
fn the_abilities_of_a_player_who_concedes_leave_the_stack() {
    let mut state = main_phase_game();
    state.add_player(Player::new(CAROL, "Carol"));
    let her_source = on_battlefield(&mut state, ALICE, creature(1, 1));
    let his_source = on_battlefield(&mut state, BOB, creature(1, 1));
    for (source, controller) in [(her_source, ALICE), (his_source, BOB)] {
        let trigger = gain_life_trigger(source, controller);
        state
            .stack
            .push(StackEntry::triggered_ability(trigger, vec![]));
    }

    concede(&mut state, BOB).unwrap();

    assert_eq!(state.stack.len(), 1);
    assert_eq!(state.stack.entries()[0].controller, ALICE);
}
