use super::activate::activate_ability;
use super::land::play_land;
use super::resolve_choice;
use super::tests_support::{main_phase_game, on_battlefield, pass_all, registered, ALICE};
use crate::game::state::tests_helper::{add_to_hand, stack_library};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const PAY_LIFE: bool = true;

fn last_log_line(state: &GameState) -> String {
    state
        .event_log
        .entries()
        .last()
        .map(|entry| entry.display_text())
        .unwrap_or_default()
}

fn logged(state: &GameState, text: &str) -> bool {
    state
        .event_log
        .entries()
        .any(|entry| entry.display_text() == text)
}

/// The first option of a choice, which is the only land in the hand.
const FIRST_OPTION: u32 = 0;

/// Answers each decision of Alice: `pay_life` to a payment, and the first
/// option to a choice of a land.
fn answer_decisions(state: &mut GameState, pay_life: bool) {
    while let Some(decision) = state.pending_decision.clone() {
        let answer = match decision.kind {
            DecisionKind::YesNo => DecisionAnswer::YesNo(pay_life),
            DecisionKind::ChooseMode { .. } => DecisionAnswer::Modes(vec![FIRST_OPTION]),
            other => panic!("unexpected decision {other:?}"),
        };
        resolve_choice(state, ALICE, answer).unwrap();
    }
}

#[test]
fn a_land_played_as_the_special_action_is_logged_as_played() {
    let mut state = main_phase_game();
    let forest = add_to_hand(&mut state, "Forest", ALICE);

    play_land(&mut state, ALICE, forest).unwrap();

    assert_eq!(last_log_line(&state), "Alice played Forest");
}

#[test]
fn a_played_land_that_waits_on_a_payment_is_logged_as_played_once_it_enters() {
    let mut state = main_phase_game();
    let pool = add_to_hand(&mut state, "Breeding Pool", ALICE);

    play_land(&mut state, ALICE, pool).unwrap();
    answer_decisions(&mut state, PAY_LIFE);

    assert!(state.battlefield.contains(&pool));
    assert!(logged(&state, "Alice played Breeding Pool"));
    assert_eq!(state.lands_played_this_turn, 1);
    assert_eq!(state.land_play, None);
}

#[test]
fn a_land_an_effect_puts_onto_the_battlefield_from_the_hand_is_not_played() {
    let mut state = main_phase_game();
    let forest = add_to_hand(&mut state, "Forest", ALICE);

    state.move_object(forest, ZoneType::Battlefield);

    assert_eq!(last_log_line(&state), "Forest was put onto the battlefield");
}

#[test]
fn a_land_put_onto_the_battlefield_from_the_library_is_logged() {
    let mut state = main_phase_game();
    let forest = stack_library(&mut state, ALICE, &["Forest"])[0];

    state.move_object(forest, ZoneType::Battlefield);

    assert_eq!(last_log_line(&state), "Forest was put onto the battlefield");
}

/// CR 305.1: Sakura-Tribe Scout puts the land onto the battlefield, so it
/// is not a land play even while it waits in the hand for its payment.
#[test]
fn a_shock_land_an_effect_puts_from_the_hand_is_not_played() {
    let mut state = main_phase_game();
    let scout = on_battlefield(&mut state, ALICE, registered("Sakura-Tribe Scout"));
    let pool = add_to_hand(&mut state, "Breeding Pool", ALICE);

    activate_ability(&mut state, ALICE, scout, 0, vec![], &[]).unwrap();
    pass_all(&mut state).unwrap();
    answer_decisions(&mut state, PAY_LIFE);

    assert!(state.battlefield.contains(&pool));
    assert!(logged(&state, "Breeding Pool was put onto the battlefield"));
    assert!(!logged(&state, "Alice played Breeding Pool"));
    assert_eq!(state.lands_played_this_turn, 0);
}
