use super::{
    bind_event_subjects, bind_x, shift_target_indices, EffectMode, ExtendedEffect, ExtendedFilter,
    ExtendedTargetKind, ObjectRef, PlayerCost, PlayerRef,
};
use crate::game::effect::{
    target_requirements, ControllerFilter, Effect, Filter, PlayerSpec, TargetKind, TargetSpec,
    Value,
};

const BOB: &str = "bob";
const SPELL: u64 = 7;

fn chosen(index: usize, kind: TargetKind) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: vec![kind],
    }
}

fn destroy(index: usize, kind: TargetKind) -> Effect {
    Effect::Destroy {
        target: chosen(index, kind),
    }
}

fn opponent() -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Opponent)
}

fn creature_with_mana_value_at_most_x() -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(TargetKind::Creature),
        controller: ControllerFilter::Any,
        filters: vec![Filter::Extended(ExtendedFilter::ManaValueAtMostX)],
    })
}

#[test]
fn shifting_moves_every_target_index_of_an_effect() {
    let mut effect = Effect::Sequence(vec![
        destroy(0, TargetKind::Creature),
        Effect::DrawCards {
            count: Value::Constant(1),
            player: PlayerSpec::TargetPlayer(1),
        },
        ExtendedEffect::Sacrifice {
            target: chosen(2, TargetKind::Artifact),
        }
        .into(),
    ]);

    shift_target_indices(&mut effect, 3);

    assert_eq!(
        target_requirements(&effect),
        vec![
            vec![],
            vec![],
            vec![],
            vec![TargetKind::Creature],
            vec![TargetKind::Player],
            vec![TargetKind::Artifact],
        ]
    );
}

#[test]
fn binding_x_writes_the_value_into_the_target_restriction() {
    let mut effect = destroy(0, creature_with_mana_value_at_most_x());

    bind_x(&mut effect, 2);

    let expected = TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(TargetKind::Creature),
        controller: ControllerFilter::Any,
        filters: vec![Filter::ManaValueLessOrEqual(2)],
    });
    assert_eq!(target_requirements(&effect), vec![vec![expected]]);
}

#[test]
fn a_declared_target_sets_the_kinds_for_a_later_player_node() {
    let effect = Effect::Sequence(vec![
        ExtendedEffect::DeclareTarget {
            index: 0,
            kinds: vec![opponent()],
        }
        .into(),
        Effect::DrawCards {
            count: Value::Constant(1),
            player: PlayerSpec::TargetPlayer(0),
        },
    ]);

    assert_eq!(target_requirements(&effect), vec![vec![opponent()]]);
}

#[test]
fn the_targets_of_a_reflexive_or_delayed_ability_are_not_targets_of_the_effect_that_makes_it() {
    let reflexive: Effect = ExtendedEffect::MayPay {
        cost: PlayerCost::Energy(3),
        then: destroy(0, TargetKind::Creature),
        description: "When you do, destroy target creature.".into(),
    }
    .into();

    // CR 603.12: the reflexive ability chooses its target when it triggers.
    assert!(target_requirements(&reflexive).is_empty());
}

#[test]
fn the_targets_of_the_modes_of_an_effect_are_its_targets() {
    let modal: Effect = ExtendedEffect::ChooseModes {
        min: 1,
        max: 1,
        modes: vec![
            EffectMode {
                label: "first".into(),
                effect: destroy(0, TargetKind::Creature),
            },
            EffectMode {
                label: "second".into(),
                effect: destroy(1, TargetKind::Land),
            },
        ],
        raised_max: None,
    }
    .into();

    assert_eq!(
        target_requirements(&modal),
        vec![vec![TargetKind::Creature], vec![TargetKind::Land]]
    );
}

#[test]
fn binding_the_event_fills_the_spell_and_the_player_and_leaves_bound_values() {
    let mut effect = Effect::Sequence(vec![
        ExtendedEffect::CounterSpell {
            spell: ObjectRef::EventObject,
        }
        .into(),
        ExtendedEffect::ExileTopOfLibrary {
            player: PlayerRef::EventPlayer,
            count: 1,
            may_cast: true,
        }
        .into(),
        ExtendedEffect::ExileTopOfLibrary {
            player: PlayerRef::DefendingPlayer,
            count: 1,
            may_cast: false,
        }
        .into(),
    ]);

    bind_event_subjects(&mut effect, Some(SPELL), Some(BOB));

    let Effect::Sequence(children) = effect else {
        panic!("expected a sequence");
    };
    let extended: Vec<&ExtendedEffect> = children
        .iter()
        .map(|child| match child {
            Effect::Extended(extended) => extended.as_ref(),
            other => panic!("expected an extended effect, got {other:?}"),
        })
        .collect();
    assert!(matches!(
        extended[0],
        ExtendedEffect::CounterSpell {
            spell: ObjectRef::Bound(SPELL)
        }
    ));
    assert!(matches!(
        extended[1],
        ExtendedEffect::ExileTopOfLibrary { player: PlayerRef::Bound(player), .. } if player == BOB
    ));
    assert!(matches!(
        extended[2],
        ExtendedEffect::ExileTopOfLibrary {
            player: PlayerRef::DefendingPlayer,
            ..
        }
    ));
}
