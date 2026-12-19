//! CR 701.21a: effects that make a player sacrifice permanents emit the
//! sacrifice, so "whenever you sacrifice" abilities and the game log see it.

use super::resolve_without_stack;
use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{graveyard, main_phase_game, ALICE, BOB};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{ControllerFilter, Effect, Selector, TargetSpec};
use crate::game::event::TriggerEvent;
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::{add_creature, add_watcher, triggers_from};
use crate::game::state::{DecisionAnswer, GameState, ResolutionContext};

const ALICE_SACRIFICED: &str = "Alice sacrificed Test Creature";
const BOB_SACRIFICED: &str = "Bob sacrificed Test Creature";

fn resolve_for_alice(state: &mut GameState, effect: ExtendedEffect) {
    let context = ResolutionContext {
        controller: ALICE.into(),
        ..Default::default()
    };
    resolve_without_stack(state, &Effect::from(effect), &context).unwrap();
}

fn times_logged(state: &GameState, text: &str) -> usize {
    state
        .event_log
        .entries()
        .filter(|entry| entry.display_text() == text)
        .count()
}

#[test]
fn a_sacrifice_effect_makes_each_controller_sacrifice() {
    let mut state = main_phase_game();
    let alice_watcher = add_watcher(&mut state, ALICE, TriggerEvent::Sacrifices, vec![]);
    let bob_watcher = add_watcher(&mut state, BOB, TriggerEvent::Sacrifices, vec![]);
    let alice_creature = add_creature(&mut state, ALICE, 2, 2);
    let bob_creature = add_creature(&mut state, BOB, 2, 2);
    let every_creature = TargetSpec::Each(Selector::Creatures {
        controller: ControllerFilter::Any,
        filters: vec![],
    });

    resolve_for_alice(
        &mut state,
        ExtendedEffect::Sacrifice {
            target: every_creature,
        },
    );

    assert_eq!(graveyard(&state, ALICE), [alice_creature]);
    assert_eq!(graveyard(&state, BOB), [bob_creature]);
    assert_eq!(triggers_from(&state, alice_watcher), 1);
    assert_eq!(triggers_from(&state, bob_watcher), 1);
    assert_eq!(times_logged(&state, ALICE_SACRIFICED), 1);
    assert_eq!(times_logged(&state, BOB_SACRIFICED), 1);
}

#[test]
fn an_opponent_sacrifices_the_permanents_they_did_not_choose_to_keep() {
    let mut state = main_phase_game();
    let kept = add_creature(&mut state, BOB, 2, 2);
    let sacrificed = add_creature(&mut state, BOB, 2, 2);
    resolve_for_alice(
        &mut state,
        ExtendedEffect::EachOpponentChoosesAndSacrificesRest,
    );

    let keep = DecisionAnswer::Objects(vec![SpellTarget::Object(kept)]);
    resolve_choice(&mut state, BOB, keep).unwrap();

    assert!(state.battlefield.contains(&kept));
    assert_eq!(graveyard(&state, BOB), [sacrificed]);
    assert_eq!(times_logged(&state, BOB_SACRIFICED), 1);
}
