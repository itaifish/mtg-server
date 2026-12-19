use super::tests_support::{answer, resolve};
use crate::engine::actions::check_state_and_triggers;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

pub const YES: bool = true;
pub const NO: bool = false;

/// Picks the option named `label` in the pending choice of modes.
pub fn choose_named(state: &mut GameState, player_id: &str, label: &str) {
    let Some(DecisionKind::ChooseMode { options, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone())
    else {
        panic!("a choice of modes is pending");
    };
    let index = options
        .iter()
        .position(|option| option == label)
        .unwrap_or_else(|| panic!("{label} is not one of {options:?}"));
    let index = u32::try_from(index).unwrap();
    answer(state, player_id, DecisionAnswer::Modes(vec![index]));
}

pub fn yes_or_no(state: &mut GameState, player_id: &str, yes: bool) {
    assert!(
        matches!(
            state
                .pending_decision
                .as_ref()
                .map(|decision| &decision.kind),
            Some(DecisionKind::YesNo)
        ),
        "a yes or no question is pending"
    );
    answer(state, player_id, DecisionAnswer::YesNo(yes));
}

/// Starts the active player's next upkeep and puts its triggers on the stack.
pub fn start_next_upkeep(state: &mut GameState) {
    state.phase = Phase::Beginning(BeginningStep::Untap);
    state.advance_phase();
    check_state_and_triggers(state);
}

/// Resolves the top of the stack and puts the triggers it made on the stack.
pub fn resolve_top(state: &mut GameState) {
    resolve(state);
    check_state_and_triggers(state);
}
