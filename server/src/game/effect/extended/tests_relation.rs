use super::super::{bind_event_subjects, shift_target_indices, ExtendedTargetKind};
use super::{target_relations, TargetController, TargetRelation};
use crate::game::effect::{target_requirements, Effect, TargetKind, TargetSpec, Value};

const BOB: &str = "bob";
const DAMAGE: u32 = 1;
const FIRST: usize = 0;
const SECOND: usize = 1;
const OFFSET: usize = 2;

fn creature_of(player: TargetController) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(TargetKind::Creature),
        player,
    })
}

fn damage(index: usize, kind: TargetKind) -> Effect {
    Effect::DealDamage {
        amount: Value::Constant(DAMAGE),
        target: TargetSpec::Chosen {
            index,
            valid_kinds: vec![kind],
        },
    }
}

/// "Deals damage to target player and to target creature that player
/// controls."
fn player_and_their_creature() -> Effect {
    Effect::Sequence(vec![
        damage(FIRST, TargetKind::Player),
        damage(SECOND, creature_of(TargetController::OfTarget(FIRST))),
    ])
}

#[test]
fn a_requirement_that_names_another_target_has_a_relation_to_it() {
    let requirements = target_requirements(&player_and_their_creature());

    assert_eq!(
        target_relations(&requirements),
        vec![TargetRelation {
            target: SECOND,
            of_target: FIRST,
        }]
    );
}

#[test]
fn a_requirement_of_a_bound_player_has_no_relation_to_another_target() {
    let bound = TargetController::Bound(BOB.to_string());
    let requirements = target_requirements(&damage(FIRST, creature_of(bound)));

    assert_eq!(target_relations(&requirements), vec![]);
}

// CR 700.2: the modes of one spell share one list of targets.
#[test]
fn shifting_the_targets_moves_the_target_a_relation_names() {
    let mut effect = player_and_their_creature();

    shift_target_indices(&mut effect, OFFSET);

    assert_eq!(
        target_requirements(&effect),
        vec![
            vec![],
            vec![],
            vec![TargetKind::Player],
            vec![creature_of(TargetController::OfTarget(FIRST + OFFSET))],
        ]
    );
}

// CR 603.2
#[test]
fn binding_the_event_gives_a_target_the_player_who_must_control_it() {
    let mut effect = damage(FIRST, creature_of(TargetController::EventPlayer));

    bind_event_subjects(&mut effect, None, Some(BOB));

    let bound = TargetController::Bound(BOB.to_string());
    assert_eq!(target_requirements(&effect), vec![vec![creature_of(bound)]]);
}

#[test]
fn binding_an_event_with_no_player_leaves_the_target_without_a_legal_choice() {
    let mut effect = damage(FIRST, creature_of(TargetController::EventPlayer));

    bind_event_subjects(&mut effect, None, None);

    assert_eq!(
        target_requirements(&effect),
        vec![vec![creature_of(TargetController::EventPlayer)]]
    );
}
