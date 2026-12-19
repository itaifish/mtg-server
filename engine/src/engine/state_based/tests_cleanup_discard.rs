use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{
    in_hand, land, life, main_phase_game, object_targets, on_battlefield, pass_all, with_trigger,
    ALICE, BOB,
};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::TriggerEvent;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const CLEANUP: Phase = Phase::Ending(EndingStep::Cleanup);
const HAND_OVER_MAXIMUM: usize = 9;
const EXCESS: usize = 2;
const LIFE_PER_DISCARD: u32 = 1;
const DISCARD_LOG_SUFFIX: &str = "discarded Test Land";

/// A permanent with "whenever a card is discarded, you gain 1 life".
fn discard_watcher(state: &mut GameState, controller: &str) {
    let definition = with_trigger(
        TriggerEvent::ZoneTransition {
            from: ZoneType::Hand,
            to: ZoneType::Graveyard,
        },
        Effect::GainLife {
            amount: Value::Constant(LIFE_PER_DISCARD),
            player: PlayerSpec::Controller,
        },
    );
    on_battlefield(state, controller, definition);
}

/// CR 514.1, 701.9a: the cleanup discard is a discard. CR 514.3a: an ability
/// that triggers on it goes on the stack in the cleanup step, the players
/// get priority, and another cleanup step follows.
#[test]
fn the_cleanup_discard_triggers_discard_abilities_and_is_logged() {
    let mut state = main_phase_game();
    discard_watcher(&mut state, BOB);
    let life_before = life(&state, BOB);
    state.phase = Phase::Ending(EndingStep::End);
    let hand: Vec<_> = (0..HAND_OVER_MAXIMUM)
        .map(|_| in_hand(&mut state, ALICE, land()))
        .collect();
    pass_all(&mut state).unwrap();

    let discarded = object_targets(&hand[..EXCESS]);
    resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(discarded)).unwrap();

    assert_eq!(state.phase, CLEANUP);
    assert_eq!(state.active_player().id, ALICE);
    assert_eq!(state.priority_player().id, ALICE);
    assert_eq!(state.stack.len(), EXCESS);
    let logged = state
        .event_log
        .entries()
        .filter(|entry| entry.display_text().ends_with(DISCARD_LOG_SUFFIX))
        .count();
    assert_eq!(logged, EXCESS);

    pass_all(&mut state).unwrap();
    pass_all(&mut state).unwrap();

    assert_eq!(
        life(&state, BOB),
        life_before + i32::try_from(EXCESS).unwrap()
    );
    pass_all(&mut state).unwrap();
    assert_eq!(state.active_player().id, BOB);
}
