//! CR 601.2c: a requirement can name more than one other target.

use super::super::ExtendedTargetKind;
use super::{target_relations, TargetController, TargetRelation};
use crate::game::effect::TargetKind;

const FIRST: usize = 0;
const SECOND: usize = 1;
const THIRD: usize = 2;
const MISSING: usize = 7;

fn controlled_by(kind: TargetKind, index: usize) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(kind),
        player: TargetController::OfTarget(index),
    })
}

fn relation(target: usize, of_target: usize) -> TargetRelation {
    TargetRelation { target, of_target }
}

#[test]
fn a_requirement_with_kinds_that_name_two_targets_has_a_relation_to_each() {
    let requirements = vec![
        vec![TargetKind::Player],
        vec![TargetKind::Player],
        vec![
            controlled_by(TargetKind::Creature, FIRST),
            controlled_by(TargetKind::Artifact, SECOND),
        ],
    ];

    assert_eq!(
        target_relations(&requirements),
        vec![relation(THIRD, FIRST), relation(THIRD, SECOND)]
    );
}

#[test]
fn a_kind_inside_another_that_names_a_second_target_has_a_relation_to_each() {
    let both = controlled_by(controlled_by(TargetKind::Creature, SECOND), FIRST);
    let requirements = vec![
        vec![TargetKind::Player],
        vec![TargetKind::Planeswalker],
        vec![both],
    ];

    assert_eq!(
        target_relations(&requirements),
        vec![relation(THIRD, FIRST), relation(THIRD, SECOND)]
    );
}

#[test]
fn two_kinds_that_name_one_target_have_one_relation_to_it() {
    let requirements = vec![
        vec![TargetKind::Player],
        vec![
            controlled_by(TargetKind::Creature, FIRST),
            controlled_by(TargetKind::Artifact, FIRST),
        ],
    ];

    assert_eq!(
        target_relations(&requirements),
        vec![relation(SECOND, FIRST)]
    );
}

#[test]
fn a_requirement_can_name_a_later_target() {
    let requirements = vec![
        vec![controlled_by(TargetKind::Creature, SECOND)],
        vec![TargetKind::Player],
    ];

    assert_eq!(
        target_relations(&requirements),
        vec![relation(FIRST, SECOND)]
    );
}

#[test]
fn a_requirement_that_names_itself_or_no_target_of_the_list_has_no_relation() {
    let requirements = vec![
        vec![controlled_by(TargetKind::Creature, FIRST)],
        vec![controlled_by(TargetKind::Creature, MISSING)],
    ];

    assert_eq!(target_relations(&requirements), vec![]);
}
