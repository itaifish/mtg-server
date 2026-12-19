use super::cast_spell;
use super::tests_support::{
    chosen, creature, free_spell, graveyard, in_hand, life, main_phase_game, object_targets,
    on_battlefield, pass_all, push_ability, ALICE, BOB,
};
use crate::game::card::CardType;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::keyword::Keyword;

const STARTING_LIFE: i32 = 20;

fn tap_target(index: usize) -> Effect {
    Effect::Tap {
        target: chosen(index, TargetKind::Creature),
    }
}

fn gain_life() -> Effect {
    Effect::GainLife {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

#[test]
fn a_spell_whose_only_target_is_gone_does_nothing() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, BOB, creature(2, 2));
    let effect = Effect::Sequence(vec![tap_target(0), gain_life()]);
    let spell = in_hand(&mut state, ALICE, free_spell(CardType::Instant, effect));
    cast_spell(&mut state, ALICE, spell, &[], object_targets(&[target])).unwrap();
    state.send_to_graveyard(target);

    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(graveyard(&state, ALICE), vec![spell]);
}

#[test]
fn a_spell_with_one_legal_target_left_skips_the_illegal_one() {
    let mut state = main_phase_game();
    let gone = on_battlefield(&mut state, BOB, creature(2, 2));
    let stays = on_battlefield(&mut state, BOB, creature(2, 2));
    let effect = Effect::Sequence(vec![tap_target(0), tap_target(1), gain_life()]);
    let spell = in_hand(&mut state, ALICE, free_spell(CardType::Instant, effect));
    cast_spell(
        &mut state,
        ALICE,
        spell,
        &[],
        object_targets(&[gone, stays]),
    )
    .unwrap();
    state.send_to_graveyard(gone);

    pass_all(&mut state).unwrap();

    assert!(!state.objects[&gone].tapped);
    assert!(state.objects[&stays].tapped);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 1);
}

#[test]
fn a_target_that_gains_hexproof_is_illegal() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, BOB, creature(2, 2));
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Instant, tap_target(0)),
    );
    cast_spell(&mut state, ALICE, spell, &[], object_targets(&[target])).unwrap();
    state
        .objects
        .get_mut(&target)
        .unwrap()
        .keywords
        .insert(Keyword::Hexproof, 1);

    pass_all(&mut state).unwrap();

    assert!(!state.objects[&target].tapped);
}

#[test]
fn an_ability_whose_only_target_is_gone_does_nothing() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, creature(1, 1));
    let target = on_battlefield(&mut state, BOB, creature(2, 2));
    let effect = Effect::Sequence(vec![tap_target(0), gain_life()]);
    push_ability(&mut state, ALICE, source, effect, object_targets(&[target]));
    state.send_to_graveyard(target);

    pass_all(&mut state).unwrap();

    assert!(state.stack.is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}
