use super::{
    target_requirements, Condition, Effect, PlayerSpec, TargetKind, TargetSpec, TokenSource, Value,
};

fn chosen(index: usize, kind: TargetKind) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: vec![kind],
    }
}

fn lose_life(player: PlayerSpec) -> Effect {
    Effect::LoseLife {
        amount: Value::Constant(1),
        player,
    }
}

#[test]
fn an_effect_with_no_chosen_target_has_no_requirements() {
    let effect = Effect::Sequence(vec![
        lose_life(PlayerSpec::Opponent),
        Effect::Tap {
            target: TargetSpec::Source,
        },
    ]);

    assert!(target_requirements(&effect).is_empty());
}

#[test]
fn a_target_player_is_a_requirement_for_a_player() {
    let effect = lose_life(PlayerSpec::TargetPlayer(0));

    assert_eq!(target_requirements(&effect), vec![vec![TargetKind::Player]]);
}

#[test]
fn requirements_come_in_index_order_from_every_branch() {
    let effect = Effect::Conditional {
        condition: Condition::StackIsEmpty,
        then_effect: Box::new(Effect::Destroy {
            target: chosen(1, TargetKind::Artifact),
        }),
        else_effect: Some(Box::new(Effect::Sequence(vec![
            Effect::GainEnergy {
                amount: Value::Constant(1),
                player: PlayerSpec::TargetPlayer(2),
            },
            Effect::Tap {
                target: chosen(0, TargetKind::Creature),
            },
        ]))),
    };

    assert_eq!(
        target_requirements(&effect),
        vec![
            vec![TargetKind::Creature],
            vec![TargetKind::Artifact],
            vec![TargetKind::Player],
        ]
    );
}

#[test]
fn two_nodes_can_share_one_target() {
    let effect = Effect::Sequence(vec![
        Effect::Tap {
            target: chosen(0, TargetKind::Creature),
        },
        Effect::DealDamage {
            amount: Value::Constant(1),
            target: chosen(0, TargetKind::Creature),
        },
    ]);

    assert_eq!(
        target_requirements(&effect),
        vec![vec![TargetKind::Creature]]
    );
}

#[test]
fn the_target_of_a_token_copy_is_a_requirement() {
    let effect = Effect::CreateToken {
        token: TokenSource::CopyOf(chosen(0, TargetKind::Creature)),
        count: Value::Constant(1),
        player: PlayerSpec::Controller,
    };

    assert_eq!(
        target_requirements(&effect),
        vec![vec![TargetKind::Creature]]
    );
}

#[test]
fn an_index_that_no_node_names_has_no_legal_kind() {
    let effect = Effect::Tap {
        target: chosen(1, TargetKind::Creature),
    };

    assert_eq!(
        target_requirements(&effect),
        vec![vec![], vec![TargetKind::Creature]]
    );
}

#[test]
fn the_name_of_an_effect_is_its_variant() {
    assert_eq!(lose_life(PlayerSpec::Each).name(), "LoseLife");
    assert_eq!(Effect::Sequence(vec![]).name(), "Sequence");
}
