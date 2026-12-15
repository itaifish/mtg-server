use super::tests_helper::{
    add_creature, add_watcher, stack_library, triggers_from, two_player_game,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{BeginningStep, CombatStep, Phase};

const ALICE: &str = "alice";
const BOB: &str = "bob";

#[test]
fn life_gained_is_tracked_per_player_and_reset_next_turn() {
    let mut state = two_player_game();
    state.gain_life(ALICE, 4);
    state.gain_life(BOB, 2);

    assert_eq!(state.turn_trackers.life_gained_by(ALICE), 4);
    assert_eq!(state.turn_trackers.life_gained_by(BOB), 2);

    state.advance_turn();

    assert_eq!(state.turn_trackers.life_gained_by(ALICE), 0);
    assert_eq!(state.turn_trackers.life_gained_by(BOB), 0);
}

#[test]
fn cards_drawn_are_tracked_per_step_and_reset_at_the_next_step() {
    let mut state = two_player_game();
    stack_library(&mut state, ALICE, &["Plains", "Mountain"]);
    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Untap));

    assert!(state.draw_card(ALICE));
    assert_eq!(state.turn_trackers.cards_drawn_this_step_by(ALICE), 1);

    state.advance_phase();

    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Upkeep));
    assert_eq!(state.turn_trackers.cards_drawn_this_step_by(ALICE), 0);
}

#[test]
fn playing_a_land_is_copied_into_the_tracker_when_the_action_is_recorded() {
    let mut state = two_player_game();
    state.lands_played_this_turn = 1;

    state.record_action();

    assert_eq!(state.turn_trackers.lands_played_by(ALICE), 1);
    assert_eq!(state.turn_trackers.lands_played_by(BOB), 0);
}

#[test]
fn spells_and_creatures_cast_are_tracked_separately() {
    let mut state = two_player_game();

    state.record_spell_cast(ALICE, true);
    state.record_spell_cast(ALICE, false);

    assert_eq!(state.turn_trackers.spells_cast_by(ALICE), 2);
    assert_eq!(state.turn_trackers.creatures_cast_by(ALICE), 1);
}

#[test]
fn creatures_that_leave_the_battlefield_are_tracked() {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, ALICE, 2, 2);

    state.send_to_graveyard(creature);

    assert!(state
        .turn_trackers
        .creatures_left_battlefield
        .contains(&creature));
}

#[test]
fn mana_added_emits_an_event() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::ManaAdded, vec![]);

    state.add_mana(ALICE, ManaType::Red, 1);

    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn restricted_mana_also_emits_an_event() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::ManaAdded, vec![]);

    state.add_mana_restricted(
        ALICE,
        ManaType::Green,
        2,
        crate::game::mana::ManaRestriction::CreatureSpell,
    );

    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn phase_started_uses_the_phase_enum_and_fires_for_the_step() {
    let mut state = two_player_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        vec![],
    );

    state.advance_phase();

    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Upkeep));
    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn phase_started_can_be_limited_to_the_active_players_turn() {
    let mut state = two_player_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
    );
    let opponent_watcher = add_watcher(
        &mut state,
        BOB,
        TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
    );

    state.advance_phase();

    assert_eq!(triggers_from(&state, watcher), 1);
    assert_eq!(triggers_from(&state, opponent_watcher), 0);
}

#[test]
fn skipped_first_strike_step_does_not_emit_an_event() {
    let mut state = two_player_game();
    let first_strike = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::PhaseStarted {
            phase: Phase::Combat(CombatStep::FirstStrikeDamage),
        },
        vec![],
    );
    let combat_damage = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::PhaseStarted {
            phase: Phase::Combat(CombatStep::CombatDamage),
        },
        vec![],
    );
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);

    state.advance_phase();

    assert_eq!(state.phase, Phase::Combat(CombatStep::CombatDamage));
    assert_eq!(triggers_from(&state, first_strike), 0);
    assert_eq!(triggers_from(&state, combat_damage), 1);
}
