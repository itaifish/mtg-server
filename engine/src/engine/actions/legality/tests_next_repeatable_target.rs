//! CR 601.2c, 115.3: the targets of a spell that names each target with
//! the word "target" are chosen one at a time, and one player or object
//! can be two of them.

use super::next_repeatable_target_choices;
use crate::engine::actions::tests_support::{main_phase_game, ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::effect::extended::{ExtendedTargetKind, TargetController};
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::add_creature;
use crate::game::state::GameState;

const SIZE: i32 = 2;
const FIRST: usize = 0;

fn creature(state: &mut GameState, owner: &str) -> ObjectId {
    add_creature(state, owner, SIZE, SIZE)
}

fn player(id: &str) -> SpellTarget {
    SpellTarget::Player(id.to_string())
}

fn object(id: ObjectId) -> SpellTarget {
    SpellTarget::Object(id)
}

fn next(
    state: &GameState,
    requirements: &[Vec<TargetKind>],
    chosen: &[SpellTarget],
) -> Vec<SpellTarget> {
    next_repeatable_target_choices(state, (ALICE, None), requirements, chosen)
}

#[test]
fn a_target_chosen_before_is_a_choice_again() {
    let mut state = main_phase_game();
    let one = creature(&mut state, BOB);
    let other = creature(&mut state, BOB);
    let requirements = vec![vec![TargetKind::Creature], vec![TargetKind::Creature]];

    assert_eq!(
        next(&state, &requirements, &[object(one)]),
        vec![object(one), object(other)]
    );
}

#[test]
fn a_target_is_a_choice_when_the_later_target_can_only_be_the_same_one() {
    let mut state = main_phase_game();
    let only = creature(&mut state, BOB);
    let requirements = vec![vec![TargetKind::Creature], vec![TargetKind::Creature]];

    assert_eq!(next(&state, &requirements, &[]), vec![object(only)]);
}

#[test]
fn a_related_target_is_a_choice_only_with_the_target_chosen_before_it() {
    let mut state = main_phase_game();
    creature(&mut state, ALICE);
    let bobs = creature(&mut state, BOB);
    let their_creature = TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(TargetKind::Creature),
        player: TargetController::OfTarget(FIRST),
    });
    let requirements = vec![vec![TargetKind::Player], vec![their_creature]];

    assert_eq!(
        next(&state, &requirements, &[player(BOB)]),
        vec![object(bobs)]
    );
}
