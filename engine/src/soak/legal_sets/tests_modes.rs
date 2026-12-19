use super::targets::mode_sets;
use super::{check_actions, Tally};
use crate::engine::actions::legality::choosable_modes;
use crate::engine::actions::tests_support::{
    in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::engine::legal_actions::for_player;
use crate::game::state::GameState;

const COMMAND: &str = "Kozilek's Command";
const WEAR_TEAR: &str = "Wear // Tear";
/// Wear alone, Tear alone, and both fused.
const WEAR_TEAR_MODE_SETS: u64 = 3;

/// Alice holds Wear // Tear, and Bob controls an artifact and an
/// enchantment.
fn wear_tear_game() -> GameState {
    let mut state = main_phase_game();
    on_battlefield(&mut state, BOB, registered("Ruby Medallion"));
    on_battlefield(&mut state, BOB, registered("Blood Moon"));
    in_hand(&mut state, ALICE, registered(WEAR_TEAR));
    state
}

#[test]
fn each_mode_with_targets_is_in_a_set_of_as_many_modes_as_the_spell_needs() {
    let mut state = main_phase_game();
    let command = in_hand(&mut state, ALICE, registered(COMMAND));
    let modes = state.objects[&command]
        .definition
        .casting
        .modes
        .clone()
        .unwrap();
    let choosable = choosable_modes(&state, ALICE, &modes, 0);

    // The creature mode has no creature to target, and the graveyard mode
    // has "up to X" targets.
    assert_eq!(mode_sets(&modes, &choosable), vec![vec![0, 1]]);
}

#[test]
fn the_check_casts_a_split_card_with_each_set_of_modes() {
    let state = wear_tear_game();
    let actions = for_player(&state, ALICE);
    let mut tally = Tally::default();

    let found = check_actions(&state, ALICE, &actions, &mut tally);

    assert_eq!(found, vec![]);
    assert_eq!(tally.casts, WEAR_TEAR_MODE_SETS);
    assert!(tally.listed_targets > 0);
}
