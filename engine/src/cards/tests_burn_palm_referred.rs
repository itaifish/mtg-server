use super::tests_allosaurus_support::offered;
use super::tests_burn_support::{cast_palm, BEARS, BOLT, MASTODON};
use super::tests_ponza_support::alice_has_priority;
use super::tests_support::{game, in_graveyard, object, permanent, resolve, ALICE, BOB};
use crate::engine::actions::tests_support::push_ability;
use crate::game::card::ObjectId;
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::extended::{ExtendedEffect, ObjectAction, ObjectRef};
use crate::game::effect::reanimator::ReanimatorEffect;
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{Condition, Effect, TargetKind, TargetSpec};
use crate::game::event::TriggerEvent;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const SACRIFICE_LATER: &str = "At the beginning of the next end step, sacrifice it.";
const NO_LIFE: u32 = 0;

fn in_exile(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let card = in_graveyard(state, owner, name);
    state.move_object(card, ZoneType::Exile);
    card
}

fn sources_offered_to_alice(state: &mut GameState) -> Vec<ObjectId> {
    alice_has_priority(state);
    cast_palm(state, ALICE);
    resolve(state);
    offered(state)
}

// CR 609.7a, 603.7c: the card that a waiting delayed triggered ability
// returns can be chosen in exile.
#[test]
fn deflecting_palm_offers_the_exiled_card_that_a_waiting_delayed_trigger_returns() {
    let mut state = game();
    let source = permanent(&mut state, BOB, BEARS);
    let blinked = permanent(&mut state, BOB, MASTODON);
    let other_exiled = in_exile(&mut state, BOB, BOLT);
    let exile_until_end_step = BlinkEffect::ExileUntilEndStep {
        target: TargetSpec::Chosen {
            index: 0,
            valid_kinds: vec![TargetKind::Permanent],
        },
        reward_source: false,
    };
    push_ability(
        &mut state,
        BOB,
        source,
        exile_until_end_step.into(),
        vec![object(blinked)],
    );
    resolve(&mut state);
    assert!(state.exile.contains(&blinked));

    let sources = sources_offered_to_alice(&mut state);

    assert!(sources.contains(&blinked));
    assert!(!sources.contains(&other_exiled));
}

// CR 609.7a: an object that a waiting delayed triggered ability names can
// be chosen "even if that object is no longer in the zone it used to be
// in".
#[test]
fn deflecting_palm_offers_a_dead_creature_that_a_waiting_delayed_trigger_names() {
    let mut state = game();
    let source = permanent(&mut state, BOB, BEARS);
    let named = permanent(&mut state, BOB, MASTODON);
    let other_dead = in_graveyard(&mut state, BOB, MASTODON);
    let sacrifice = ExtendedEffect::OnObjects {
        objects: state.object_epoch(named).into_iter().collect(),
        action: ObjectAction::Sacrifice,
    };
    state.continuous_effects.add_delayed_trigger(
        source,
        BOB,
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![],
        sacrifice.into(),
        SACRIFICE_LATER,
    );
    state.move_object(named, ZoneType::Graveyard);

    let sources = sources_offered_to_alice(&mut state);

    assert!(sources.contains(&named));
    assert!(!sources.contains(&other_dead));
}

// CR 609.7a: a card in a graveyard that the effect of an ability on the
// stack names without targeting it can be chosen.
#[test]
fn deflecting_palm_offers_the_card_that_an_ability_on_the_stack_names() {
    let mut state = game();
    let source = permanent(&mut state, BOB, BEARS);
    let named = in_graveyard(&mut state, BOB, MASTODON);
    let other = in_graveyard(&mut state, BOB, MASTODON);
    let card = state.object_epoch(named).unwrap();
    let exile_it: Effect = ReanimatorEffect::ExileCopiedCard { card }.into();
    push_ability(
        &mut state,
        BOB,
        source,
        Effect::Sequence(vec![exile_it]),
        vec![],
    );

    let sources = sources_offered_to_alice(&mut state);

    assert!(sources.contains(&named));
    assert!(!sources.contains(&other));
}

// CR 609.7a: "that creature" of a triggered ability with an intervening
// "if" can be chosen after the creature died.
#[test]
fn deflecting_palm_offers_the_event_object_that_an_ability_on_the_stack_names() {
    let mut state = game();
    let source = permanent(&mut state, BOB, BEARS);
    let that_creature = in_graveyard(&mut state, BOB, MASTODON);
    let other = in_graveyard(&mut state, BOB, MASTODON);
    let sacrifice_it: Effect = ToolboxEffect::SacrificeAtEndOfCombat {
        creature: ObjectRef::Bound(that_creature),
    }
    .into();
    let with_intervening_if = Effect::Conditional {
        condition: Condition::LifeAtOrAbove(NO_LIFE),
        then_effect: Box::new(sacrifice_it),
        else_effect: None,
    };
    push_ability(&mut state, BOB, source, with_intervening_if, vec![]);

    let sources = sources_offered_to_alice(&mut state);

    assert!(sources.contains(&that_creature));
    assert!(!sources.contains(&other));
}
