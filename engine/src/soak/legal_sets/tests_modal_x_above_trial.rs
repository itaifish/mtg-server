use super::tests_x_above_trial::ULAMOG;
use super::{check_actions, Tally};
use crate::engine::actions::legality::{choosable_modes, ANY_X};
use crate::engine::actions::tests_support::{
    in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::engine::legal_actions::{for_player, LegalAction};

const COMMAND: &str = "Kozilek's Command";
/// "Exile target creature with mana value X or less."
const EXILE_CREATURE_MODE: u32 = 2;
/// `mode_sets` pairs each mode that has targets with another mode: tokens
/// with scry, and exile with tokens. The graveyard mode has no card to
/// target.
const MODE_SETS_WITH_ULAMOG: u64 = 2;

/// Kozilek's Command can exile Ulamog, the Ceaseless Hunger, whose mana
/// value of 10 is above every X the check tries by default. The check
/// offers the exile mode as the engine does, and casts each set of modes
/// that includes it.
#[test]
fn a_mode_restricted_by_x_is_offered_for_a_target_above_the_trial_values() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, BOB, registered(ULAMOG));
    let spell = in_hand(&mut state, ALICE, registered(COMMAND));
    let modes = state.objects[&spell]
        .definition
        .casting
        .modes
        .clone()
        .unwrap();
    let actions: Vec<LegalAction> = for_player(&state, ALICE)
        .into_iter()
        .filter(|action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == spell))
        .collect();
    let mut tally = Tally::default();

    let found = check_actions(&state, ALICE, &actions, &mut tally);

    assert!(choosable_modes(&state, ALICE, &modes, ANY_X).contains(&EXILE_CREATURE_MODE));
    assert_eq!(found, vec![]);
    assert_eq!(tally.casts, MODE_SETS_WITH_ULAMOG);
}
