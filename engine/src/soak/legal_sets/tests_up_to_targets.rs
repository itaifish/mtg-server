use super::super::{check_state, Tally};
use crate::engine::actions::tests_support::{
    chosen, creature, land, main_phase_game, on_battlefield, ALICE, BOB,
};
use crate::engine::triggers::process_pending_triggers;
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::{Effect, TargetKind};
use crate::game::event::PendingTrigger;
use crate::game::state::GameState;

const SLOTS: usize = 2;
const DESCRIPTION: &str = "Tap up to two target creatures.";

/// Alice's land has a triggered ability that taps up to two target
/// creatures, the shape of Seasoned Cryomancer's stun trigger, and it waits
/// for her to choose targets among Bob's `creatures` creatures.
fn waiting_for_up_to_two(creatures: usize) -> GameState {
    let mut state = main_phase_game();
    let source_id = on_battlefield(&mut state, ALICE, land());
    for power in 0..creatures {
        let size = i32::try_from(power).unwrap() + 1;
        on_battlefield(&mut state, BOB, creature(size, size));
    }
    let taps = (0..SLOTS)
        .map(|index| Effect::Tap {
            target: chosen(index, TargetKind::Creature),
        })
        .collect();
    state.pending_triggers.push(PendingTrigger {
        source_id,
        controller: ALICE.into(),
        effect: RampEffect::UpToTargets {
            fewest: 0,
            effect: Box::new(Effect::Sequence(taps)),
        }
        .into(),
        needs_targets: true,
        target_optional: true,
        description: DESCRIPTION.into(),
    });
    process_pending_triggers(&mut state);
    state
}

/// CR 115.3: "up to two target creatures" uses the word "target" once, so
/// the check names two different creatures.
#[test]
fn the_check_fills_up_to_two_targets_with_different_creatures() {
    let state = waiting_for_up_to_two(SLOTS);

    assert_eq!(check_state(&state, &mut Tally::default()), vec![]);
}

/// CR 601.2c, 603.3d: with one creature in play, the check names it alone.
#[test]
fn the_check_names_fewer_targets_when_too_few_creatures_are_listed() {
    let state = waiting_for_up_to_two(1);

    assert_eq!(check_state(&state, &mut Tally::default()), vec![]);
}
