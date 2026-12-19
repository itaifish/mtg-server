use super::tests_allosaurus_support::{choose_objects, offered};
use super::tests_burn_support::{
    cast_palm, creature_hits, palm_names, BEARS, BEARS_DAMAGE, BOLT, STARTING_LIFE,
};
use super::tests_ponza_support::{alice_has_priority, bob_has_priority};
use super::tests_support::{
    definition, game, in_graveyard, life, object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::tests_support::push_ability;
use crate::game::effect::allosaurus::face_down_definition;
use crate::game::effect::burn::{BurnAmount, BurnEffect};
use crate::game::event::TriggerEvent;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::zone::ZoneType;

const DELAYED_DAMAGE: u32 = 2;
const DELAYED_TRIGGER: &str =
    "At the beginning of the next end step, deals 2 damage to that player.";

fn damage_alice() -> BurnEffect {
    BurnEffect::DamageThatPlayer {
        amount: BurnAmount::Fixed(DELAYED_DAMAGE),
        player: Some(ALICE.into()),
    }
}

// CR 609.7a: an object that a waiting prevention effect refers to can be
// chosen. Bob's Palm would deal the damage of Alice's creature to Alice,
// and Alice's Palm turns that damage on Bob.
#[test]
fn deflecting_palm_offers_the_palm_of_a_waiting_shield_and_prevents_its_damage() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    bob_has_priority(&mut state);
    let bobs_palm = palm_names(&mut state, BOB, bears);
    alice_has_priority(&mut state);
    let alices_palm = cast_palm(&mut state, ALICE);
    resolve(&mut state);

    let sources = offered(&state);
    assert!(sources.contains(&bobs_palm));
    assert!(!sources.contains(&alices_palm));
    choose_objects(&mut state, ALICE, &[bobs_palm]);
    creature_hits(&mut state, bears, BOB);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - BEARS_DAMAGE as i32);
}

// CR 609.7a, 603.7d: the spell that made a delayed triggered ability that
// waits to trigger can be chosen from its owner's graveyard.
#[test]
fn deflecting_palm_offers_the_source_of_a_waiting_delayed_trigger() {
    let mut state = game();
    let spent = in_graveyard(&mut state, BOB, BOLT);
    state.continuous_effects.add_delayed_trigger(
        spent,
        BOB,
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![],
        damage_alice().into(),
        DELAYED_TRIGGER,
    );

    cast_palm(&mut state, ALICE);
    resolve(&mut state);

    assert!(offered(&state).contains(&spent));
}

// CR 609.7a: a card in a graveyard that an ability on the stack targets is
// an object that an object on the stack refers to.
#[test]
fn deflecting_palm_offers_an_object_that_an_ability_on_the_stack_targets() {
    let mut state = game();
    let source = permanent(&mut state, BOB, BEARS);
    let targeted = in_graveyard(&mut state, ALICE, BOLT);
    let untargeted = in_graveyard(&mut state, ALICE, BOLT);
    push_ability(
        &mut state,
        BOB,
        source,
        damage_alice().into(),
        vec![object(targeted)],
    );

    cast_palm(&mut state, ALICE);
    resolve(&mut state);

    let sources = offered(&state);
    assert!(sources.contains(&targeted));
    assert!(!sources.contains(&untargeted));
}

// CR 609.7a: a face-up object in the command zone can be chosen.
#[test]
fn deflecting_palm_offers_an_emblem_in_the_command_zone() {
    let mut state = game();
    state.create_emblem(&BOB.into(), vec![]);
    let emblem = *state.command.first().unwrap();

    cast_palm(&mut state, ALICE);
    resolve(&mut state);

    assert!(offered(&state).contains(&emblem));
}

// CR 609.7a: an object in the command zone can be chosen only while it is
// face up.
#[test]
fn deflecting_palm_does_not_offer_a_face_down_object_in_the_command_zone() {
    let mut state = game();
    let hidden = in_graveyard(&mut state, BOB, BEARS);
    state.move_object(hidden, ZoneType::Command);
    let face_down = face_down_definition(&definition(BEARS));
    state
        .objects
        .get_mut(&hidden)
        .unwrap()
        .become_copy(face_down);
    state.create_emblem(&BOB.into(), vec![]);

    cast_palm(&mut state, ALICE);
    resolve(&mut state);

    let face_up: Vec<_> = state
        .command
        .iter()
        .copied()
        .filter(|object_id| *object_id != hidden)
        .collect();
    assert!(state.command.contains(&hidden));
    assert_eq!(offered(&state), face_up);
}
