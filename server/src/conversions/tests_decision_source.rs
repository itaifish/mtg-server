use mtg_engine::engine::actions::cast_spell_with;
use mtg_engine::engine::actions::tests_support::{
    cast_and_resolve, in_hand, land, main_phase_game, on_battlefield, push_ability, registered,
    ALICE, BOB, TRIGGER_DESCRIPTION,
};
use mtg_engine::game::card::{CardDefinition, CardType};
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::effect::extended::ExtendedEffect;
use mtg_engine::game::effect::{Effect, PlayerSpec, Value};
use mtg_engine::game::event::PendingTrigger;
use mtg_engine::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

use super::game_state_output;

/// A modal instant, so casting it asks for a mode before anything moves.
const MODAL_INSTANT: &str = "Wear // Tear";
const OPPOSING_SOURCE: &str = "Opposing Relic";
const TRIGGER_SOURCE: &str = "Watchful Idol";
/// The name `free_spell` gives the spell that `cast_and_resolve` casts.
const RESOLVING_SPELL: &str = "Test Spell";
const LIFE: u32 = 1;

fn artifact(name: &str) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        card_types: vec![CardType::Artifact],
        ..Default::default()
    }
}

fn gain_life() -> Effect {
    Effect::GainLife {
        amount: Value::Constant(LIFE),
        player: PlayerSpec::Controller,
    }
}

fn source_name(state: &GameState) -> Option<String> {
    game_state_output(state, Some(ALICE))
        .pending_decision
        .expect("Alice has a decision")
        .source_name
}

// CR 601.2b: the choices of a cast are made before the spell is on the
// stack, so the top of the stack is not the object that asks.
#[test]
fn a_cast_choice_made_in_response_names_the_card_being_cast() {
    let mut state = main_phase_game();
    let relic = on_battlefield(&mut state, BOB, artifact(OPPOSING_SOURCE));
    push_ability(&mut state, BOB, relic, gain_life(), vec![]);
    let spell = in_hand(&mut state, ALICE, registered(MODAL_INSTANT));
    let request = CastRequest {
        object_id: spell,
        ..Default::default()
    };

    cast_spell_with(&mut state, ALICE, request).unwrap();

    assert_eq!(state.stack.len(), 1, "the spell is not on the stack yet");
    assert_eq!(source_name(&state).as_deref(), Some(MODAL_INSTANT));
}

// CR 608.2d: a choice made while a spell resolves comes from that spell.
#[test]
fn a_choice_of_a_resolving_spell_names_the_spell() {
    let mut state = main_phase_game();
    let may: Effect = ExtendedEffect::May {
        effect: gain_life(),
        description: "Gain 1 life".into(),
    }
    .into();

    cast_and_resolve(&mut state, may, vec![]).unwrap();

    assert_eq!(source_name(&state).as_deref(), Some(RESOLVING_SPELL));
}

// CR 603.3d: the targets of a triggered ability are chosen as it is put on
// the stack, and the object it triggered from asks for them.
#[test]
fn a_trigger_target_choice_names_the_source_of_the_trigger() {
    let mut state = main_phase_game();
    let relic = on_battlefield(&mut state, BOB, artifact(OPPOSING_SOURCE));
    push_ability(&mut state, BOB, relic, gain_life(), vec![]);
    let idol = on_battlefield(&mut state, ALICE, artifact(TRIGGER_SOURCE));
    state.pending_triggers.push(PendingTrigger {
        source_id: idol,
        controller: ALICE.into(),
        effect: gain_life(),
        needs_targets: true,
        target_optional: false,
        description: TRIGGER_DESCRIPTION.into(),
    });
    state.pending_decision = Some(PendingDecision {
        player_id: ALICE.into(),
        kind: DecisionKind::YesNo,
        prompt: String::new(),
        continuation: Continuation::after(AnswerContinuation::TriggerTargets { trigger_index: 0 }),
    });

    assert_eq!(source_name(&state).as_deref(), Some(TRIGGER_SOURCE));
}

#[test]
fn a_decision_that_no_object_asks_has_no_source_name() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, land());
    state.pending_decision = Some(PendingDecision {
        player_id: ALICE.into(),
        kind: DecisionKind::YesNo,
        prompt: String::new(),
        continuation: Continuation::after(AnswerContinuation::Continue),
    });

    assert_eq!(source_name(&state), None);
}
