use super::*;
use crate::engine::actions::tests_support::{
    chosen, creature, in_hand, main_phase_game, on_battlefield, pass_all, push_ability, registered,
    ALICE, BOB,
};
use crate::engine::actions::{check_state_and_triggers, resolve_choice};
use crate::game::card::ObjectId;
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::DecisionAnswer;

const BINDING: &str = "Leyline Binding";
const SOURCE_FIELD: &str = "source";
const FIRST_TARGET: usize = 0;
const POWER: i32 = 2;
const TOUGHNESS: i32 = 2;

fn enter_and_target(state: &mut GameState, binding: ObjectId, target: ObjectId) {
    state.move_onto_battlefield(binding, &ALICE.to_string());
    check_state_and_triggers(state);
    let targets = DecisionAnswer::Objects(vec![SpellTarget::Object(target)]);
    resolve_choice(state, ALICE, targets).unwrap();
}

// CR 610.3b, 400.7: the Binding that came back is a new object, so the
// ability of the one that left exiles nothing.
#[test]
fn the_ability_of_a_binding_that_left_and_came_back_exiles_nothing() {
    let mut state = main_phase_game();
    let first = on_battlefield(&mut state, BOB, creature(POWER, TOUGHNESS));
    let second = on_battlefield(&mut state, BOB, creature(POWER, TOUGHNESS));
    let binding = in_hand(&mut state, ALICE, registered(BINDING));
    enter_and_target(&mut state, binding, first);

    state.move_object(binding, ZoneType::Hand);
    enter_and_target(&mut state, binding, second);
    pass_all(&mut state).unwrap();
    assert!(state.exile.contains(&second));
    pass_all(&mut state).unwrap();

    assert!(state.stack.is_empty());
    assert!(state.battlefield.contains(&first));
    let linked: Vec<ObjectId> = state
        .exiled_until_leaves
        .iter()
        .map(|link| link.card.object_id)
        .collect();
    assert_eq!(linked, vec![second]);
}

#[test]
fn an_ability_stored_without_its_source_exiles_while_the_binding_stays() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, BOB, creature(POWER, TOUGHNESS));
    let binding = on_battlefield(&mut state, ALICE, registered(BINDING));
    let effect = DomainEffect::ExileUntilSourceLeaves {
        target: chosen(FIRST_TARGET, TargetKind::Permanent),
        source: state.object_epoch(binding),
    };
    let mut stored = serde_json::to_value(&effect).unwrap();
    let fields = stored[effect.name()].as_object_mut().unwrap();
    assert!(fields.remove(SOURCE_FIELD).is_some());
    let loaded: DomainEffect = serde_json::from_value(stored).unwrap();
    assert!(matches!(
        loaded,
        DomainEffect::ExileUntilSourceLeaves { source: None, .. }
    ));

    let targets = vec![SpellTarget::Object(target)];
    push_ability(&mut state, ALICE, binding, loaded.into(), targets);
    pass_all(&mut state).unwrap();

    assert!(state.exile.contains(&target));
    assert_eq!(state.exiled_until_leaves.len(), 1);
}
