use super::{
    effect_as_cast, Mode, ModeEffect, Modes, TargetLimit, AMBIGUOUS_TARGETS, WRONG_TARGET_COUNT,
};
use crate::game::effect::{target_requirements, Effect, PlayerSpec, TargetKind, TargetSpec, Value};
use crate::game::stack::SpellTarget;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn destroy(kind: TargetKind) -> Effect {
    Effect::Destroy {
        target: TargetSpec::Chosen {
            index: 0,
            valid_kinds: vec![kind],
        },
    }
}

fn draw() -> Effect {
    Effect::DrawCards {
        count: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

fn mill_target_player() -> Effect {
    Effect::Mill {
        count: Value::Constant(1),
        player: PlayerSpec::TargetPlayer(0),
    }
}

fn mode(effect: ModeEffect) -> Mode {
    Mode {
        label: "test mode".into(),
        effect,
    }
}

/// Modes: destroy target creature; draw a card; any number of target
/// players mill; destroy target land; up to X target players mill.
fn modes() -> Modes {
    Modes {
        min: 2,
        max: 2,
        options: vec![
            mode(ModeEffect::Fixed(destroy(TargetKind::Creature))),
            mode(ModeEffect::Fixed(draw())),
            mode(ModeEffect::PerTarget {
                limit: TargetLimit::Any,
                effect: mill_target_player(),
            }),
            mode(ModeEffect::Fixed(destroy(TargetKind::Land))),
            mode(ModeEffect::PerTarget {
                limit: TargetLimit::UpToX,
                effect: mill_target_player(),
            }),
        ],
    }
}

fn players() -> Vec<SpellTarget> {
    vec![
        SpellTarget::Player(ALICE.into()),
        SpellTarget::Player(BOB.into()),
    ]
}

#[test]
fn chosen_modes_are_in_printed_order() {
    assert_eq!(Modes::in_printed_order(&[3, 0]), [0, 3]);
}

#[test]
fn targets_are_split_between_the_modes_in_order() {
    let targets = vec![SpellTarget::Object(1), SpellTarget::Object(2)];

    let split = modes().split_targets(&[0, 3], &targets);

    assert_eq!(
        split,
        Ok(vec![
            vec![SpellTarget::Object(1)],
            vec![SpellTarget::Object(2)]
        ])
    );
}

#[test]
fn a_mode_with_a_variable_count_takes_the_targets_that_are_left() {
    let mut targets = vec![SpellTarget::Object(1)];
    targets.extend(players());

    let split = modes().split_targets(&[0, 2], &targets);

    assert_eq!(split, Ok(vec![vec![SpellTarget::Object(1)], players()]));
    assert_eq!(
        modes().split_targets(&[0, 2], &[SpellTarget::Object(1)]),
        Ok(vec![vec![SpellTarget::Object(1)], vec![]])
    );
}

#[test]
fn a_wrong_number_of_targets_is_an_error() {
    let one = [SpellTarget::Object(1)];

    assert_eq!(
        modes().split_targets(&[0, 3], &one),
        Err(WRONG_TARGET_COUNT)
    );
    assert_eq!(modes().split_targets(&[0, 2], &[]), Err(WRONG_TARGET_COUNT));
    assert_eq!(
        modes().split_targets(&[0, 1], &players()),
        Err(WRONG_TARGET_COUNT)
    );
}

#[test]
fn two_modes_with_variable_counts_cannot_share_one_list() {
    assert_eq!(
        modes().split_targets(&[2, 4], &players()),
        Err(AMBIGUOUS_TARGETS)
    );
}

#[test]
fn the_effect_as_cast_gives_each_mode_its_targets_in_one_list() {
    let effect = effect_as_cast(None, Some(&modes()), &[0, 2, 3], &[1, 2, 1], 0).unwrap();

    assert_eq!(
        target_requirements(&effect),
        vec![
            vec![TargetKind::Creature],
            vec![TargetKind::Player],
            vec![TargetKind::Player],
            vec![TargetKind::Land],
        ]
    );
}

#[test]
fn a_spell_without_modes_is_cast_with_its_printed_effect() {
    let printed = destroy(TargetKind::Creature);

    let effect = effect_as_cast(Some(&printed), None, &[], &[], 0).unwrap();

    assert_eq!(
        target_requirements(&effect),
        vec![vec![TargetKind::Creature]]
    );
    assert!(effect_as_cast(None, None, &[], &[], 0).is_none());
}

#[test]
fn a_target_limit_reads_x() {
    assert_eq!(TargetLimit::UpTo(3).max(7), 3);
    assert_eq!(TargetLimit::UpToX.max(7), 7);
    assert_eq!(TargetLimit::Any.max(7), u32::MAX);
}
