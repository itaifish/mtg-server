use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::{CombatState, GameState};

fn in_combat_damage() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.combat = Some(CombatState::default());
    state
}

// CR 511.3
#[test]
fn combat_lasts_through_the_end_of_combat_step() {
    let mut state = in_combat_damage();

    state.advance_phase();

    assert_eq!(state.phase, Phase::Combat(CombatStep::EndOfCombat));
    assert!(state.combat.is_some());
}

#[test]
fn combat_ends_as_the_end_of_combat_step_ends() {
    let mut state = in_combat_damage();
    state.advance_phase();

    state.advance_phase();

    assert_eq!(state.phase, Phase::PostcombatMain);
    assert!(state.combat.is_none());
}
