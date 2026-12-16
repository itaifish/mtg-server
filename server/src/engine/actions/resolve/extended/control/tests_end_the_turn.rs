//! CR 723.1c: an effect that ends the turn checks state-based actions
//! before the cleanup step begins.

use crate::engine::actions::tests_support::{
    cast_and_resolve, chosen, creature, free_spell, graveyard, life, main_phase_game,
    on_battlefield, pass_all, with_trigger, ALICE, BOB,
};
use crate::game::card::{CardInstance, CardType, ObjectId};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::TriggerEvent;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::state::{GameState, GameStatus};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;
const TOUGHNESS: i32 = 2;
const LETHAL_DAMAGE: u32 = 2;
const DEATH_LIFE: u32 = 3;
const FIRST_TARGET: usize = 0;
const NO_X: u32 = 0;

fn gain(amount: u32) -> Effect {
    Effect::GainLife {
        amount: Value::Constant(amount),
        player: PlayerSpec::Controller,
    }
}

/// "Deal 2 damage to target creature. End the turn."
fn damage_then_end_the_turn() -> Effect {
    Effect::Sequence(vec![
        Effect::DealDamage {
            amount: Value::Constant(LETHAL_DAMAGE),
            target: chosen(FIRST_TARGET, TargetKind::Creature),
        },
        ControlEffect::EndTheTurnIfYours.into(),
    ])
}

/// A copy of a spell that Bob controls, on the stack.
fn spell_copy_on_stack(state: &mut GameState) -> ObjectId {
    let copy_id = state.new_object_id();
    let definition = free_spell(CardType::Instant, gain(DEATH_LIFE));
    let mut copy = CardInstance::new(copy_id, BOB, definition);
    copy.is_copy = true;
    state.objects.insert(copy_id, copy);
    state.push_to_stack(StackEntry::spell(copy_id, BOB, vec![], NO_X));
    copy_id
}

// CR 723.1c: the creature with lethal damage is destroyed before the
// cleanup step begins. CR 723.1f: nothing triggered, so no player gets
// priority in the cleanup step and the next turn starts.
#[test]
fn a_state_based_action_of_ending_the_turn_gives_no_priority_in_the_cleanup_step() {
    let mut state = main_phase_game();
    let victim = on_battlefield(&mut state, BOB, creature(1, TOUGHNESS));
    let turn = state.turn_number;

    let targets = vec![SpellTarget::Object(victim)];
    cast_and_resolve(&mut state, damage_then_end_the_turn(), targets).unwrap();

    assert_eq!(graveyard(&state, BOB), vec![victim]);
    assert_eq!(state.turn_number, turn + 1);
    assert_eq!(state.active_player().id, BOB);
}

// CR 723.1b: a copy of a spell that was exiled from the stack ceases to
// exist the next time state-based actions are checked. CR 723.1c: that
// check is before the cleanup step, so the cleanup step gives no priority.
#[test]
fn a_spell_copy_exiled_by_ending_the_turn_ceases_to_exist() {
    let mut state = main_phase_game();
    let copy = spell_copy_on_stack(&mut state);
    let turn = state.turn_number;

    cast_and_resolve(&mut state, ControlEffect::EndTheTurnIfYours.into(), vec![]).unwrap();

    assert!(!state.objects.contains_key(&copy));
    assert!(!state.exile.contains(&copy));
    assert_eq!(state.turn_number, turn + 1);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 723.1f: an ability that triggers on the state-based action of CR
// 723.1c goes on the stack in the cleanup step, and the active player gets
// priority there.
#[test]
fn an_ability_that_triggers_as_the_turn_ends_goes_on_the_stack_in_the_cleanup_step() {
    let mut state = main_phase_game();
    let victim = on_battlefield(&mut state, BOB, creature(1, TOUGHNESS));
    let dies = TriggerEvent::ZoneTransition {
        from: ZoneType::Battlefield,
        to: ZoneType::Graveyard,
    };
    on_battlefield(&mut state, BOB, with_trigger(dies, gain(DEATH_LIFE)));
    let turn = state.turn_number;

    let targets = vec![SpellTarget::Object(victim)];
    cast_and_resolve(&mut state, damage_then_end_the_turn(), targets).unwrap();

    assert_eq!(state.phase, Phase::Ending(EndingStep::Cleanup));
    assert_eq!(state.turn_number, turn);
    assert_eq!(state.stack.len(), 1);
    assert_eq!(state.priority_player().id, ALICE);
    pass_all(&mut state).unwrap();
    assert_eq!(life(&state, BOB), STARTING_LIFE + DEATH_LIFE as i32);
}

// CR 723.1c, 704.5b: each player drew from an empty library, so the check
// ends the game and no cleanup step begins.
#[test]
fn ending_the_turn_after_every_player_lost_ends_the_game() {
    let mut state = main_phase_game();
    for player_id in [ALICE, BOB] {
        state
            .player_zones
            .get_mut(player_id)
            .unwrap()
            .library
            .clear();
    }
    let effect = Effect::Sequence(vec![
        Effect::DrawCards {
            count: Value::Constant(1),
            player: PlayerSpec::Each,
        },
        ControlEffect::EndTheTurnIfYours.into(),
    ]);
    let turn = state.turn_number;

    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    assert_eq!(state.status, GameStatus::Finished);
    assert!(state.players.iter().all(|player| player.has_lost));
    assert_eq!(state.turn_number, turn);
}
