use super::{SpellTarget, Stack, StackEntry, StackEntryKind};
use crate::game::card::ObjectId;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::PendingTrigger;

const CONTROLLER: &str = "alice";
const OTHER_PLAYER: &str = "bob";
const SPELL: ObjectId = 1;
const SOURCE: ObjectId = 2;
const X: u32 = 3;
const DESCRIPTION: &str = "gain 1 life";

fn trigger() -> PendingTrigger {
    PendingTrigger {
        source_id: SOURCE,
        controller: CONTROLLER.into(),
        effect: Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: DESCRIPTION.into(),
    }
}

fn stack_with_spell_and_ability() -> Stack {
    let mut stack = Stack::default();
    stack.push(StackEntry::spell(SPELL, CONTROLLER, vec![], X));
    stack.push(StackEntry::triggered_ability(trigger(), vec![]));
    stack
}

#[test]
fn a_spell_is_on_the_stack_and_the_source_of_an_ability_is_not() {
    let stack = stack_with_spell_and_ability();

    assert!(stack.contains(&SPELL));
    assert!(!stack.contains(&SOURCE));
}

#[test]
fn removing_the_source_of_an_ability_leaves_the_ability() {
    let mut stack = stack_with_spell_and_ability();

    stack.remove(&SOURCE);
    assert_eq!(stack.len(), 2);

    stack.remove(&SPELL);
    assert_eq!(stack.len(), 1);
    assert_eq!(stack.entries()[0].source_id(), SOURCE);
}

#[test]
fn a_triggered_ability_carries_the_trigger_and_its_targets() {
    let targets = vec![SpellTarget::Player(CONTROLLER.into())];

    let entry = StackEntry::triggered_ability(trigger(), targets.clone());

    assert_eq!(entry.controller, CONTROLLER);
    assert_eq!(entry.targets, targets);
    assert!(matches!(
        &entry.kind,
        StackEntryKind::Ability { source_id: SOURCE, description, .. } if description == DESCRIPTION
    ));
}

#[test]
fn an_entry_saved_without_x_loads_with_x_zero() {
    let mut json = serde_json::to_value(StackEntry::spell(SPELL, CONTROLLER, vec![], X)).unwrap();
    json.as_object_mut().unwrap().remove("x");

    let entry: StackEntry = serde_json::from_value(json).unwrap();

    assert_eq!(entry.x, 0);
    assert_eq!(entry.source_id(), SPELL);
}

#[test]
fn the_abilities_of_a_player_who_left_come_off_the_stack() {
    let mut stack = stack_with_spell_and_ability();

    stack.remove_abilities_of_other_players(&[CONTROLLER.into()]);
    assert_eq!(stack.len(), 2);

    stack.remove_abilities_of_other_players(&[OTHER_PLAYER.into()]);
    assert_eq!(stack.len(), 1);
    assert!(stack.contains(&SPELL));
}
