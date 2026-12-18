//! CR 115.1: the check of a spell whose second target depends on its
//! first, such as Searing Blaze.

use super::{check_actions, Tally};
use crate::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::state::{GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const BLAZE: &str = "Searing Blaze";
const PLANESWALKER: &str = "Liliana of the Veil";
const SIZE: i32 = 2;
/// Three players and a planeswalker, then three creatures.
const LISTED_TARGETS: u64 = 7;

fn three_players_with_creatures() -> GameState {
    let mut state = main_phase_game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    for owner in [ALICE, BOB, CAROL] {
        on_battlefield(&mut state, owner, creature(SIZE, SIZE));
    }
    on_battlefield(&mut state, CAROL, registered(PLANESWALKER));
    state
}

#[test]
fn the_check_tries_each_listed_target_with_a_target_it_goes_with() {
    let mut state = three_players_with_creatures();
    let blaze = in_hand(&mut state, ALICE, registered(BLAZE));
    let actions: Vec<LegalAction> = for_player(&state, ALICE)
        .into_iter()
        .filter(|action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == blaze))
        .collect();
    let mut tally = Tally::default();

    let found = check_actions(&state, ALICE, &actions, &mut tally);

    assert_eq!(found, vec![]);
    assert_eq!(tally.listed_targets, LISTED_TARGETS);
    assert_eq!(tally.unsettled, 0);
    assert_eq!(tally.unsettled_unlisted, 0);
}
