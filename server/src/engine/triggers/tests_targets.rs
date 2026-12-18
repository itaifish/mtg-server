use super::process_pending_triggers;
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::{
    assert_illegal, chosen, creature, gain_life_trigger, keep_trigger_order, land, main_phase_game,
    object_targets, on_battlefield, pass_all, pending_trigger, ALICE, BOB, TRIGGER_DESCRIPTION,
};
use crate::engine::actions::{choose_trigger_targets, concede, pass_priority};
use crate::game::card::ObjectId;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::PendingTrigger;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState, Player};

const CAROL: &str = "carol";
const STARTING_LIFE: i32 = 20;

fn tap_target_creature(source_id: ObjectId, controller: &str) -> PendingTrigger {
    let effect = Effect::Tap {
        target: chosen(0, TargetKind::Creature),
    };
    pending_trigger(source_id, controller, effect)
}

/// Alice controls a source whose ability waits for a target, and Bob
/// controls two creatures it can target.
fn game_waiting_for_targets() -> (GameState, [ObjectId; 2]) {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    let creatures = [
        on_battlefield(&mut state, BOB, creature(1, 1)),
        on_battlefield(&mut state, BOB, creature(2, 2)),
    ];
    state
        .pending_triggers
        .push(tap_target_creature(source, ALICE));
    process_pending_triggers(&mut state);
    (state, creatures)
}

#[test]
fn an_ability_with_one_legal_target_takes_it() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    let only_creature = on_battlefield(&mut state, BOB, creature(1, 1));
    state
        .pending_triggers
        .push(tap_target_creature(source, ALICE));

    process_pending_triggers(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(
        state.stack.entries()[0].targets,
        object_targets(&[only_creature])
    );
}

#[test]
fn an_ability_with_no_legal_target_is_removed() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    state
        .pending_triggers
        .push(tap_target_creature(source, ALICE));

    process_pending_triggers(&mut state);

    assert!(state.pending_triggers.is_empty());
    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
}

#[test]
fn an_ability_with_several_legal_targets_waits_for_its_controller() {
    let (state, creatures) = game_waiting_for_targets();

    let choice = state.pending_decision.as_ref().unwrap();
    assert_eq!(choice.player_id, ALICE);
    assert_eq!(
        choice.prompt,
        format!("Choose targets for Test Land: {TRIGGER_DESCRIPTION}")
    );
    assert!(matches!(
        &choice.kind,
        DecisionKind::ChooseObjects { min: 1, max: 1, legal, .. }
            if legal == &creatures.iter().copied().map(SpellTarget::Object).collect::<Vec<_>>()
    ));
    assert_eq!(state.pending_triggers.len(), 1);
    assert!(state.stack.is_empty());
}

#[test]
fn abilities_behind_one_that_waits_stay_pending() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    on_battlefield(&mut state, BOB, creature(1, 1));
    on_battlefield(&mut state, BOB, creature(2, 2));
    state
        .pending_triggers
        .push(gain_life_trigger(source, ALICE));
    state
        .pending_triggers
        .push(tap_target_creature(source, ALICE));
    state.pending_triggers.push(gain_life_trigger(source, BOB));

    process_pending_triggers(&mut state);
    keep_trigger_order(&mut state);

    assert_eq!(state.stack.len(), 1);
    assert_eq!(state.pending_triggers.len(), 2);
}

#[test]
fn the_chosen_targets_go_on_the_stack_with_the_ability() {
    let (mut state, creatures) = game_waiting_for_targets();
    let chosen_creature = creatures[1];

    choose_trigger_targets(&mut state, ALICE, object_targets(&[chosen_creature])).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.pending_triggers.is_empty());
    assert_eq!(
        state.stack.entries()[0].targets,
        object_targets(&[chosen_creature])
    );

    pass_all(&mut state).unwrap();
    assert!(state.objects[&chosen_creature].tapped);
    assert!(!state.objects[&creatures[0]].tapped);
}

#[test]
fn an_illegal_target_is_rejected_and_the_choice_stays() {
    let (mut state, _) = game_waiting_for_targets();

    let result = choose_trigger_targets(&mut state, ALICE, vec![SpellTarget::Player(BOB.into())]);

    assert_illegal(result, ILLEGAL_TARGET);
    assert!(state.pending_decision.is_some());
    assert_eq!(state.pending_triggers.len(), 1);
}

#[test]
fn only_the_controller_chooses_the_targets() {
    let (mut state, creatures) = game_waiting_for_targets();

    let result = choose_trigger_targets(&mut state, BOB, object_targets(&creatures[..1]));

    assert!(result.is_err());
    assert!(state.stack.is_empty());
}

#[test]
fn a_trigger_whose_target_is_gone_does_nothing_when_it_resolves() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    let only_creature = on_battlefield(&mut state, BOB, creature(1, 1));
    let effect = Effect::Sequence(vec![
        Effect::Tap {
            target: chosen(0, TargetKind::Creature),
        },
        Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
    ]);
    state
        .pending_triggers
        .push(pending_trigger(source, ALICE, effect));
    process_pending_triggers(&mut state);
    state.send_to_graveyard(only_creature);

    pass_all(&mut state).unwrap();

    assert!(state.stack.is_empty());
    assert_eq!(state.get_player(ALICE).unwrap().life_total, STARTING_LIFE);
}

#[test]
fn a_concession_asks_for_the_targets_again() {
    let (mut state, creatures) = game_waiting_for_targets();
    state.add_player(Player::new(CAROL, "Carol"));
    let her_creature = on_battlefield(&mut state, CAROL, creature(3, 3));

    concede(&mut state, BOB).unwrap();

    assert!(creatures.iter().all(|id| !state.battlefield.contains(id)));
    assert!(state.pending_decision.is_none());
    assert_eq!(
        state.stack.entries()[0].targets,
        object_targets(&[her_creature]),
        "one legal target is left, so the ability takes it"
    );
    pass_priority(&mut state, ALICE).unwrap();
}
