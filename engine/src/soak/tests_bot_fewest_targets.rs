use super::bot::Bot;
use super::style::Style;
use crate::engine::actions::tests_support::{
    main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;

const SEEDS: u64 = 20;
const FORCE: &str = "Force of Vigor";
const ARTIFACT: &str = "Amulet of Vigor";
/// CR 601.2c: Force of Vigor takes "up to two target artifacts and/or
/// enchantments".
const FEWEST: usize = 0;
const ONE_TARGET: usize = 1;

fn artifact_or_enchantment() -> Vec<Vec<TargetKind>> {
    vec![vec![TargetKind::Artifact, TargetKind::Enchantment]; 2]
}

// CR 115.3
#[test]
fn a_bot_aims_up_to_two_targets_at_the_only_artifact_once() {
    let mut state = main_phase_game();
    let artifact = on_battlefield(&mut state, ALICE, registered(ARTIFACT));
    let force = on_battlefield(&mut state, BOB, registered(FORCE));
    let requirements = artifact_or_enchantment();

    for seed in 0..SEEDS {
        let targets = Bot::new(seed, Style::Classic)
            .choose_targets(&state, BOB, force, (&requirements, Some(FEWEST)))
            .unwrap();

        assert_eq!(targets.len(), ONE_TARGET, "seed {seed}");
        assert_eq!(targets[0], SpellTarget::Object(artifact));
    }
}

#[test]
fn a_bot_repeats_a_target_for_an_action_that_needs_every_target() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, registered(ARTIFACT));
    let force = on_battlefield(&mut state, BOB, registered(FORCE));
    let requirements = artifact_or_enchantment();

    let targets = Bot::new(0, Style::Classic)
        .choose_targets(&state, BOB, force, (&requirements, None))
        .unwrap();

    assert_eq!(targets.len(), requirements.len());
}
