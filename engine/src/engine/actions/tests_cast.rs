use super::cast::UNEQUAL_X;
use super::legality::{ILLEGAL_TARGET, NOT_SORCERY_SPEED};
use super::tests_support::{
    assert_illegal, chosen, creature, free_spell, in_hand, main_phase_game, object_targets,
    on_battlefield, pass_all, with_trigger, ALICE, BOB, TRIGGER_DESCRIPTION,
};
use super::{cast_spell, pass_priority, ActionError};
use crate::game::card::CardType;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::TriggerEvent;
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::stack::{SpellTarget, StackEntryKind};

fn one_energy() -> Effect {
    Effect::GainEnergy {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

fn tap_target_creature() -> Effect {
    Effect::Tap {
        target: chosen(0, TargetKind::Creature),
    }
}

fn paid_with(count: usize) -> SymbolPayment {
    SymbolPayment {
        paid_with: vec![ManaType::Green; count],
    }
}

#[test]
fn casting_a_spell_triggers_abilities_that_watch_for_it() {
    let mut state = main_phase_game();
    on_battlefield(
        &mut state,
        BOB,
        with_trigger(TriggerEvent::SpellCast, one_energy()),
    );
    let spell = in_hand(&mut state, ALICE, creature(1, 1));

    cast_spell(&mut state, ALICE, spell, &[], vec![]).unwrap();

    let top = state.stack.entries().last().unwrap();
    assert_eq!(state.stack.len(), 2);
    assert_eq!(top.controller, BOB);
    assert!(matches!(
        &top.kind,
        StackEntryKind::Ability { description, .. } if description == TRIGGER_DESCRIPTION
    ));
}

#[test]
fn a_target_of_the_wrong_kind_is_rejected() {
    let mut state = main_phase_game();
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Instant, tap_target_creature()),
    );

    let result = cast_spell(
        &mut state,
        ALICE,
        spell,
        &[],
        vec![SpellTarget::Player(BOB.into())],
    );

    assert_illegal(result, ILLEGAL_TARGET);
    assert!(state.is_in_hand(ALICE, spell));
}

#[test]
fn a_spell_takes_exactly_the_targets_it_requires() {
    let mut state = main_phase_game();
    let targets = [
        on_battlefield(&mut state, BOB, creature(1, 1)),
        on_battlefield(&mut state, BOB, creature(1, 1)),
    ];
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Instant, tap_target_creature()),
    );

    let result = cast_spell(&mut state, ALICE, spell, &[], object_targets(&targets));

    assert!(matches!(result, Err(ActionError::Illegal(_))));
    assert!(state.is_in_hand(ALICE, spell));
}

#[test]
fn every_x_in_a_cost_takes_the_same_amount_of_mana() {
    let mut state = main_phase_game();
    let mut definition = free_spell(CardType::Instant, one_energy());
    definition.mana_cost = Some(ManaCost {
        symbols: vec![ManaSymbol::X, ManaSymbol::X],
    });
    let spell = in_hand(&mut state, ALICE, definition);
    state.add_mana(ALICE, ManaType::Green, 3);

    let result = cast_spell(
        &mut state,
        ALICE,
        spell,
        &[paid_with(1), paid_with(2)],
        vec![],
    );

    assert_illegal(result, UNEQUAL_X);
    assert!(state.is_in_hand(ALICE, spell));
}

#[test]
fn a_creature_cannot_be_cast_in_the_turn_of_another_player() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, BOB, creature(1, 1));
    pass_priority(&mut state, ALICE).unwrap();

    let result = cast_spell(&mut state, BOB, spell, &[], vec![]);

    assert_illegal(result, NOT_SORCERY_SPEED);
}

#[test]
fn a_creature_with_flash_can_be_cast_in_the_turn_of_another_player() {
    let mut state = main_phase_game();
    let mut definition = creature(1, 1);
    definition.keywords.insert(Keyword::Flash, 1);
    let spell = in_hand(&mut state, BOB, definition);
    pass_priority(&mut state, ALICE).unwrap();

    cast_spell(&mut state, BOB, spell, &[], vec![]).unwrap();
    pass_all(&mut state).unwrap();

    assert!(state.battlefield.contains(&spell));
}
