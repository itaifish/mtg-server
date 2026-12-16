use super::bot::{Bot, BotAction};
use super::decisions::{minimal_answer, repeated_first_answer, submit};
use super::style::Style;
use super::tests_support_trample::waiting_for_a_trample_division;

const SEEDS: u64 = 20;

/// CR 702.19b: the minimal answer spreads the 3 damage over both blockers
/// and the player, so the 2/2 gets 1 and the engine refuses it.
#[test]
fn a_spread_trample_division_without_lethal_damage_is_refused() {
    let mut state = waiting_for_a_trample_division();
    let decision = state.pending_decision.clone().unwrap();
    let answer = minimal_answer(&decision).unwrap();

    assert!(submit(&mut state, &decision, answer).is_err());
}

/// CR 510.1c: all the damage on the first blocker needs no lethal damage
/// on the other blocker.
#[test]
fn a_trample_division_can_give_all_the_damage_to_the_first_blocker() {
    let mut state = waiting_for_a_trample_division();
    let decision = state.pending_decision.clone().unwrap();
    let answer = repeated_first_answer(&decision).unwrap();

    let result = submit(&mut state, &decision, answer);

    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn every_bot_answers_a_trample_division_that_spreading_cannot_settle() {
    for style in [Style::Classic, Style::Extended, Style::Purposeful] {
        for seed in 0..SEEDS {
            let mut state = waiting_for_a_trample_division();
            let action = Bot::new(seed, style).step(&mut state);

            assert!(
                matches!(action, Ok(Some(BotAction::Answer { .. }))),
                "{style:?} seed {seed}: {action:?}"
            );
            assert!(state.pending_decision.is_none());
        }
    }
}
