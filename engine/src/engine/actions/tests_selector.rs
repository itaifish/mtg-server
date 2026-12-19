use super::selector::{condition_holds, select};
use super::tests_support::{
    creature, land, main_phase_game, object_targets, on_battlefield, push_ability, ALICE, BOB,
};
use super::ActionError;
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, Value,
};
use crate::game::stack::SpellTarget;

fn creatures(controller: ControllerFilter) -> Selector {
    Selector::Creatures {
        controller,
        filters: vec![],
    }
}

fn permanents(controller: ControllerFilter) -> Selector {
    Selector::Permanents {
        controller,
        filters: vec![],
    }
}

#[test]
fn a_selector_matches_by_controller_and_type() {
    let mut state = main_phase_game();
    let her_creature = on_battlefield(&mut state, ALICE, creature(1, 1));
    let her_land = on_battlefield(&mut state, ALICE, land());
    let his_creature = on_battlefield(&mut state, BOB, creature(1, 1));

    let matched = |selector: Selector| select(&state, &selector, ALICE).unwrap();

    assert_eq!(
        matched(creatures(ControllerFilter::You)),
        object_targets(&[her_creature])
    );
    assert_eq!(
        matched(creatures(ControllerFilter::Opponent)),
        object_targets(&[his_creature])
    );
    assert_eq!(
        matched(creatures(ControllerFilter::Any)),
        object_targets(&[her_creature, his_creature])
    );
    assert_eq!(
        matched(permanents(ControllerFilter::You)),
        object_targets(&[her_creature, her_land])
    );
}

#[test]
fn a_player_selector_matches_each_player_in_turn_order() {
    let state = main_phase_game();
    let selector = Selector::Players { filters: vec![] };

    assert_eq!(
        select(&state, &selector, BOB).unwrap(),
        vec![
            SpellTarget::Player(ALICE.into()),
            SpellTarget::Player(BOB.into())
        ]
    );
}

#[test]
fn a_player_selector_with_filters_is_unimplemented() {
    let state = main_phase_game();
    let selector = Selector::Players {
        filters: vec![Filter::PowerLessOrEqual(1)],
    };

    let result = select(&state, &selector, ALICE);

    assert!(matches!(result, Err(ActionError::Unimplemented(_))));
}

#[test]
fn an_opponent_condition_holds_only_for_a_permanent_of_an_opponent() {
    let mut state = main_phase_game();
    let condition = Condition::OpponentControlsPermanent(creatures(ControllerFilter::Any));
    on_battlefield(&mut state, ALICE, creature(1, 1));

    assert!(!condition_holds(&state, &condition, ALICE).unwrap());
    assert!(condition_holds(&state, &condition, BOB).unwrap());
}

#[test]
fn the_stack_condition_reads_the_stack() {
    let mut state = main_phase_game();
    assert!(condition_holds(&state, &Condition::StackIsEmpty, ALICE).unwrap());

    let source = on_battlefield(&mut state, ALICE, creature(1, 1));
    let effect = Effect::GainLife {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    };
    push_ability(&mut state, ALICE, source, effect, vec![]);

    assert!(!condition_holds(&state, &Condition::StackIsEmpty, ALICE).unwrap());
}
