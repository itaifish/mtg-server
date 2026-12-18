//! CR 603.3d, 601.2c: the targets of a triggered ability are chosen
//! together, so a target that another target restricts fits it.

use super::process_pending_triggers;
use crate::engine::actions::choose_trigger_targets;
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::{
    assert_illegal, creature, land, main_phase_game, on_battlefield, pending_trigger, registered,
    ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::effect::extended::{ExtendedTargetKind, TargetController};
use crate::game::effect::{Effect, TargetKind, TargetSpec, Value};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const PLANESWALKER: &str = "Liliana of the Veil";
const DAMAGE: u32 = 1;
const SIZE: i32 = 2;
const FIRST: usize = 0;
const SECOND: usize = 1;

fn three_player_game() -> GameState {
    let mut state = main_phase_game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    state
}

fn damage(index: usize, valid_kinds: Vec<TargetKind>) -> Effect {
    Effect::DealDamage {
        amount: Value::Constant(DAMAGE),
        target: TargetSpec::Chosen { index, valid_kinds },
    }
}

/// Alice's ability "deals 1 damage to target `first` and 1 damage to
/// target creature that player or that planeswalker's controller controls"
/// triggers.
fn trigger_with_related_targets(state: &mut GameState, first: Vec<TargetKind>) {
    let source = on_battlefield(state, ALICE, land());
    let their_creature = TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(TargetKind::Creature),
        player: TargetController::OfTarget(FIRST),
    });
    let effect = Effect::Sequence(vec![
        damage(FIRST, first),
        damage(SECOND, vec![their_creature]),
    ]);
    state
        .pending_triggers
        .push(pending_trigger(source, ALICE, effect));
    process_pending_triggers(state);
}

fn player(id: &str) -> SpellTarget {
    SpellTarget::Player(id.to_string())
}

fn object(id: ObjectId) -> SpellTarget {
    SpellTarget::Object(id)
}

fn offered(state: &GameState) -> Vec<SpellTarget> {
    match &state.pending_decision.as_ref().expect("a choice").kind {
        DecisionKind::ChooseObjects { legal, .. } => legal.clone(),
        other => panic!("not a choice of targets: {other:?}"),
    }
}

#[test]
fn an_ability_offers_only_targets_that_fit_a_related_target() {
    let mut state = three_player_game();
    let bobs = on_battlefield(&mut state, BOB, creature(SIZE, SIZE));
    let carols = on_battlefield(&mut state, CAROL, creature(SIZE, SIZE));

    trigger_with_related_targets(&mut state, vec![TargetKind::Player]);

    assert_eq!(
        offered(&state),
        vec![player(BOB), player(CAROL), object(bobs), object(carols)]
    );
}

#[test]
fn a_related_target_of_another_player_is_refused_and_the_ability_asks_again() {
    let mut state = three_player_game();
    let bobs = on_battlefield(&mut state, BOB, creature(SIZE, SIZE));
    let carols = on_battlefield(&mut state, CAROL, creature(SIZE, SIZE));
    trigger_with_related_targets(&mut state, vec![TargetKind::Player]);
    let waiting = serde_json::to_value(&state).unwrap();

    let refused = choose_trigger_targets(&mut state, ALICE, vec![player(BOB), object(carols)]);

    assert_illegal(refused, ILLEGAL_TARGET);
    assert_eq!(serde_json::to_value(&state).unwrap(), waiting);

    choose_trigger_targets(&mut state, ALICE, vec![player(BOB), object(bobs)]).unwrap();

    assert!(state.pending_triggers.is_empty());
    assert_eq!(
        state.stack.entries()[0].targets,
        vec![player(BOB), object(bobs)]
    );
}

#[test]
fn an_ability_with_one_choice_of_related_targets_takes_it() {
    let mut state = main_phase_game();
    let bobs = on_battlefield(&mut state, BOB, creature(SIZE, SIZE));

    trigger_with_related_targets(&mut state, vec![TargetKind::Player]);

    assert!(state.pending_decision.is_none());
    assert_eq!(
        state.stack.entries()[0].targets,
        vec![player(BOB), object(bobs)]
    );
}

// CR 603.3d: Carol's planeswalker is the one first target and Bob's
// creature the one creature, and the two don't fit each other.
#[test]
fn an_ability_with_no_choice_of_related_targets_is_removed() {
    let mut state = three_player_game();
    on_battlefield(&mut state, CAROL, registered(PLANESWALKER));
    on_battlefield(&mut state, BOB, creature(SIZE, SIZE));

    trigger_with_related_targets(&mut state, vec![TargetKind::Planeswalker]);

    assert!(state.pending_triggers.is_empty());
    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
}
