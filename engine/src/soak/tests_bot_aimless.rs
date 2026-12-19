use super::bot::{is_aimless, Bot, BotAction};
use super::style::Style;
use crate::engine::actions::tests_support::{
    in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const SEEDS: u64 = 20;
const FORCE: &str = "Force of Vigor";
const ARTIFACT: &str = "Amulet of Vigor";
const FOREST: &str = "Forest";
/// Force of Vigor costs {2}{G}{G}.
const FOREST_COUNT: usize = 4;

/// Alice in her main phase with Force of Vigor in hand and the Forests to
/// pay for it.
fn force_in_hand() -> GameState {
    let mut state = main_phase_game();
    for _ in 0..FOREST_COUNT {
        on_battlefield(&mut state, ALICE, registered(FOREST));
    }
    in_hand(&mut state, ALICE, registered(FORCE));
    state
}

fn casts(action: Option<BotAction>) -> bool {
    matches!(action, Some(BotAction::Cast { card, .. }) if card == FORCE)
}

#[test]
fn a_spell_with_targets_and_none_chosen_is_aimless() {
    let requirements = vec![vec![TargetKind::Artifact]];

    assert!(is_aimless(&requirements, &[]));
    assert!(!is_aimless(
        &requirements,
        &[SpellTarget::Player(BOB.into())]
    ));
    assert!(!is_aimless(&[], &[]));
}

#[test]
fn a_bot_does_not_cast_force_of_vigor_with_nothing_to_destroy() {
    for seed in 0..SEEDS {
        let mut state = force_in_hand();

        let action = Bot::new(seed, Style::Classic).step(&mut state).unwrap();

        assert!(!casts(action), "seed {seed}");
    }
}

#[test]
fn a_bot_casts_force_of_vigor_at_an_artifact() {
    for seed in 0..SEEDS {
        let mut state = force_in_hand();
        on_battlefield(&mut state, BOB, registered(ARTIFACT));

        let action = Bot::new(seed, Style::Classic).step(&mut state).unwrap();

        assert!(casts(action), "seed {seed}");
    }
}
