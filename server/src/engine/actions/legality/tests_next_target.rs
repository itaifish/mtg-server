//! CR 601.2c: the targets of a spell cast while an ability resolves are
//! chosen one at a time.

use super::super::targets::check_targets_from;
use super::next_target_choices;
use crate::engine::actions::tests_support::{main_phase_game, ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::effect::extended::{ExtendedTargetKind, TargetController};
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::add_creature;
use crate::game::state::{GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const SIZE: i32 = 2;
const FIRST: usize = 0;
const SECOND: usize = 1;

fn three_player_game() -> GameState {
    let mut state = main_phase_game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    state
}

fn creature(state: &mut GameState, owner: &str) -> ObjectId {
    add_creature(state, owner, SIZE, SIZE)
}

fn player(id: &str) -> SpellTarget {
    SpellTarget::Player(id.to_string())
}

fn object(id: ObjectId) -> SpellTarget {
    SpellTarget::Object(id)
}

fn creature_of(index: usize) -> Vec<TargetKind> {
    vec![TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(TargetKind::Creature),
        player: TargetController::OfTarget(index),
    })]
}

/// "Target player and target creature that player controls."
fn player_and_their_creature() -> Vec<Vec<TargetKind>> {
    vec![vec![TargetKind::Player], creature_of(FIRST)]
}

fn next(
    state: &GameState,
    requirements: &[Vec<TargetKind>],
    chosen: &[SpellTarget],
) -> Vec<SpellTarget> {
    next_target_choices(state, (ALICE, None), requirements, chosen)
}

#[test]
fn the_first_target_is_a_choice_that_leaves_a_choice_for_the_related_target() {
    let mut state = three_player_game();
    creature(&mut state, BOB);
    creature(&mut state, CAROL);

    let first = next(&state, &player_and_their_creature(), &[]);

    assert_eq!(first, vec![player(BOB), player(CAROL)]);
}

#[test]
fn the_related_target_is_a_choice_only_with_the_target_chosen_before_it() {
    let mut state = three_player_game();
    let alices = creature(&mut state, ALICE);
    let bobs = creature(&mut state, BOB);
    creature(&mut state, CAROL);
    let requirements = player_and_their_creature();

    assert_eq!(
        next(&state, &requirements, &[player(BOB)]),
        vec![object(bobs)]
    );
    assert_eq!(
        next(&state, &requirements, &[player(ALICE)]),
        vec![object(alices)]
    );
}

#[test]
fn each_choice_made_in_order_passes_the_check_of_the_cast() {
    let mut state = three_player_game();
    creature(&mut state, ALICE);
    creature(&mut state, BOB);
    creature(&mut state, BOB);
    let requirements = player_and_their_creature();

    let firsts = next(&state, &requirements, &[]);
    assert_eq!(firsts, vec![player(ALICE), player(BOB)]);
    for first in firsts {
        let seconds = next(&state, &requirements, std::slice::from_ref(&first));
        assert!(!seconds.is_empty());
        for second in seconds {
            let targets = [first.clone(), second];
            assert!(check_targets_from(&state, ALICE, None, &requirements, &targets).is_ok());
        }
    }
}

#[test]
fn a_target_that_names_a_later_target_leaves_a_choice_for_it() {
    let mut state = three_player_game();
    let bobs = creature(&mut state, BOB);
    let requirements = vec![creature_of(SECOND), vec![TargetKind::Player]];

    assert_eq!(next(&state, &requirements, &[]), vec![object(bobs)]);
    assert_eq!(
        next(&state, &requirements, &[object(bobs)]),
        vec![player(BOB)]
    );
}

#[test]
fn no_target_is_a_choice_when_a_later_target_has_none() {
    let state = three_player_game();
    let requirements = vec![vec![TargetKind::Player], vec![TargetKind::Creature]];

    assert_eq!(next(&state, &requirements, &[]), vec![]);
}

#[test]
fn a_target_chosen_before_is_not_a_choice_again() {
    let mut state = three_player_game();
    let one = creature(&mut state, BOB);
    let other = creature(&mut state, BOB);
    let requirements = vec![vec![TargetKind::Creature], vec![TargetKind::Creature]];

    assert_eq!(
        next(&state, &requirements, &[object(one)]),
        vec![object(other)]
    );
}

#[test]
fn a_target_is_no_choice_when_the_later_target_could_only_be_the_same_one() {
    let mut state = three_player_game();
    creature(&mut state, BOB);
    let requirements = vec![vec![TargetKind::Creature], vec![TargetKind::Creature]];

    assert_eq!(next(&state, &requirements, &[]), vec![]);
}

#[test]
fn a_spell_with_every_target_chosen_has_no_next_target() {
    let mut state = three_player_game();
    let bobs = creature(&mut state, BOB);
    let chosen = [player(BOB), object(bobs)];

    assert_eq!(next(&state, &player_and_their_creature(), &chosen), vec![]);
}
