use super::resolve_choice;
use super::tests_support::{
    cast_and_resolve, chosen, creature, free_spell, graveyard, in_hand, in_library, life,
    main_phase_game, on_battlefield, pass_all, push_ability, ALICE, BOB,
};
use crate::engine::state_based;
use crate::game::card::{CardInstance, CardType};
use crate::game::casting::CastingRules;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter};
use crate::game::effect::{Effect, Filter, PlayerSpec, TargetKind, Value};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{CombatState, DecisionAnswer, DecisionKind};

const STARTING_LIFE: i32 = 20;
const CREATURE_POWER: i32 = 4;
const THEN_LIFE: u32 = 2;
const AFTER_LIFE: u32 = 3;
const FIRST_TARGET: usize = 0;

fn gain(amount: Value) -> Effect {
    Effect::GainLife {
        amount,
        player: PlayerSpec::Controller,
    }
}

fn destroy_then(then: Effect, power_as_x: bool) -> Effect {
    let target = || chosen(FIRST_TARGET, TargetKind::Creature);
    ControlEffect::ForTargetController {
        target: target(),
        first: Box::new(Effect::Destroy { target: target() }),
        then: Box::new(then),
        power_as_x,
    }
    .into()
}

// "Its controller gains 2 life. You gain 3 life.": the second effect goes
// back to the controller of the spell.
#[test]
fn an_effect_for_the_targets_controller_hands_the_resolution_back() {
    let mut state = main_phase_game();
    let victim = on_battlefield(&mut state, BOB, creature(CREATURE_POWER, 1));
    let effect = Effect::Sequence(vec![
        destroy_then(gain(Value::Constant(THEN_LIFE)), false),
        gain(Value::Constant(AFTER_LIFE)),
    ]);

    cast_and_resolve(&mut state, effect, vec![SpellTarget::Object(victim)]).unwrap();

    assert_eq!(graveyard(&state, BOB), vec![victim]);
    assert_eq!(life(&state, BOB), STARTING_LIFE + THEN_LIFE as i32);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + AFTER_LIFE as i32);
}

// CR 608.2h: the power is read before the creature leaves the battlefield.
#[test]
fn the_targets_controller_reads_the_last_known_power_as_x() {
    let mut state = main_phase_game();
    let victim = on_battlefield(&mut state, BOB, creature(CREATURE_POWER, 1));

    let effect = destroy_then(gain(Value::X), true);
    cast_and_resolve(&mut state, effect, vec![SpellTarget::Object(victim)]).unwrap();

    assert_eq!(life(&state, BOB), STARTING_LIFE + CREATURE_POWER);
}

#[test]
fn a_decision_of_the_targets_controller_keeps_the_rest_of_the_resolution() {
    let mut state = main_phase_game();
    let victim = on_battlefield(&mut state, BOB, creature(CREATURE_POWER, 1));
    let may_gain = ExtendedEffect::May {
        effect: gain(Value::Constant(THEN_LIFE)),
        description: "Gain 2 life".into(),
    };
    let effect = Effect::Sequence(vec![
        destroy_then(may_gain.into(), false),
        gain(Value::Constant(AFTER_LIFE)),
    ]);

    cast_and_resolve(&mut state, effect, vec![SpellTarget::Object(victim)]).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, BOB);
    assert_eq!(decision.kind, DecisionKind::YesNo);
    resolve_choice(&mut state, BOB, DecisionAnswer::YesNo(true)).unwrap();

    assert_eq!(life(&state, BOB), STARTING_LIFE + THEN_LIFE as i32);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + AFTER_LIFE as i32);
}

#[test]
fn looking_at_more_cards_than_the_library_holds_looks_at_them_all() {
    let mut state = main_phase_game();
    let cards = in_library(&mut state, ALICE, 2);
    let look = ControlEffect::LookAtTopMayTake {
        count: 5,
        filters: vec![Filter::Extended(ExtendedFilter::CardType(CardType::Land))],
    };

    cast_and_resolve(&mut state, look.into(), vec![]).unwrap();
    let DecisionKind::ChooseObjects {
        legal, min, max, ..
    } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected a choice of a card");
    };
    assert_eq!((*min, *max, legal.len()), (0, 1, 2));
    let answer = DecisionAnswer::Objects(vec![SpellTarget::Object(cards[0])]);
    resolve_choice(&mut state, ALICE, answer).unwrap();

    assert!(state.player_zones[ALICE].hand.contains(&cards[0]));
    assert_eq!(state.player_zones[ALICE].library, vec![cards[1]]);
}

// CR 723.1b, 723.1d: the abilities on the stack are gone, the spells are
// exiled, and no creature is attacking as the next turn begins.
#[test]
fn ending_the_turn_exiles_the_stack_and_starts_the_next_turn() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, BOB, creature(1, 1));
    push_ability(
        &mut state,
        BOB,
        source,
        gain(Value::Constant(THEN_LIFE)),
        vec![],
    );
    let waiting = free_spell(CardType::Instant, gain(Value::Constant(THEN_LIFE)));
    let waiting = in_hand(&mut state, ALICE, waiting);
    super::cast_spell(&mut state, ALICE, waiting, &[], vec![]).unwrap();
    state.combat = Some(CombatState::default());
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    let turn = state.turn_number;

    let ender = cast_and_resolve(&mut state, ControlEffect::EndTheTurnIfYours.into(), vec![]);

    let ender = ender.unwrap();
    assert!(state.stack.is_empty());
    assert!(state.exile.contains(&waiting));
    assert!(state.exile.contains(&ender));
    assert!(state.combat.is_none());
    assert_eq!(state.turn_number, turn + 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

#[test]
fn ending_the_turn_does_nothing_on_another_players_turn() {
    let mut state = main_phase_game();
    state.active_player_index = 1;
    state.priority_index = 0;
    let turn = state.turn_number;

    let ender = cast_and_resolve(&mut state, ControlEffect::EndTheTurnIfYours.into(), vec![]);

    assert_eq!(state.turn_number, turn);
    assert_eq!(graveyard(&state, ALICE), vec![ender.unwrap()]);
}

// CR 704.5e: a copy of a card outside the stack and the battlefield ceases
// to exist.
#[test]
fn a_copy_of_a_card_in_exile_ceases_to_exist() {
    let mut state = main_phase_game();
    let copy_id = state.new_object_id();
    let mut copy = CardInstance::new(copy_id, ALICE, creature(1, 1));
    copy.is_copy = true;
    state.objects.insert(copy_id, copy);
    state.exile.insert(copy_id);

    assert!(state_based::check(&mut state));

    assert!(!state.objects.contains_key(&copy_id));
    assert!(state.exile.is_empty());
}

// CR 101.2: "can't be countered" wins over "counter target spell".
#[test]
fn a_spell_that_cant_be_countered_resolves_through_a_counterspell() {
    let mut state = main_phase_game();
    let mut sturdy = free_spell(CardType::Instant, gain(Value::Constant(THEN_LIFE)));
    sturdy.casting = CastingRules {
        cant_be_countered: true,
        ..Default::default()
    };
    let sturdy = in_hand(&mut state, ALICE, sturdy);
    super::cast_spell(&mut state, ALICE, sturdy, &[], vec![]).unwrap();
    let counter = Effect::Counter {
        target: chosen(FIRST_TARGET, TargetKind::Spell),
    };

    cast_and_resolve(&mut state, counter, vec![SpellTarget::Object(sturdy)]).unwrap();
    assert!(state.stack.contains(&sturdy));
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + THEN_LIFE as i32);
}

// CR 723.1d: the turn also ends when the effect resolves after a decision
// of the same resolution.
#[test]
fn ending_the_turn_after_a_decision_starts_the_next_turn() {
    let mut state = main_phase_game();
    let may_gain = ExtendedEffect::May {
        effect: gain(Value::Constant(THEN_LIFE)),
        description: "Gain 2 life".into(),
    };
    let effect = Effect::Sequence(vec![
        may_gain.into(),
        ControlEffect::EndTheTurnIfYours.into(),
    ]);
    let turn = state.turn_number;

    let ender = cast_and_resolve(&mut state, effect, vec![]).unwrap();
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(true)).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + THEN_LIFE as i32);
    assert!(state.exile.contains(&ender));
    assert_eq!(state.turn_number, turn + 1);
    assert_eq!(state.active_player().id, BOB);
}
