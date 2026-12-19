use std::collections::HashMap;

use super::etb::{enter_battlefield_under_tapped, Entry};
use super::tests_support::{
    cast_and_resolve, in_hand, life, main_phase_game, on_battlefield, pass_all, push_ability,
    registered, ALICE,
};
use super::{concede, resolve_choice};
use crate::game::ability::{Abilities, AbilityCost, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{
    ControllerFilter, Effect, PlayerSpec, Selector, TargetSpec, TokenDefinition, TokenSource, Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::stack::StackEntryKind;
use crate::game::state::tests_helper::{add_watcher, triggers_from};
use crate::game::state::{CombatState, DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const ASKER: &str = "Asker";
const GREETER: &str = "Greeter";
const SHOCK_LAND: &str = "Sacred Foundry";
const ATTACK_BOB: &str = "Attack bob";
const ENTRY_LIFE: u32 = 1;
const SIZE: i32 = 1;
const THREE_TOKENS: u32 = 3;
const TWO_TOKENS: u32 = 2;
/// Each of two permanents that enter together sees the other one enter.
const SEEN_BY_TWO: usize = 2;

/// "Whenever another creature enters, you gain 1 life."
fn greets_other_creatures() -> TriggeredAbility {
    TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::Not(Box::new(TriggerFilter::IsSelf))],
        effect: Effect::GainLife {
            amount: Value::Constant(ENTRY_LIFE),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: "Whenever another creature enters, you gain 1 life.".into(),
    }
}

fn greeter_abilities() -> Abilities {
    Abilities {
        triggered: HashMap::from([(ZoneType::Battlefield, vec![greets_other_creatures()])]),
        ..Default::default()
    }
}

/// "As this enters, you may pay 1 life. If you don't, it enters tapped."
fn asks_as_it_enters() -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![],
        modification: EventModification::ChooseOrElse {
            cost: vec![AbilityCost::PayLife(ENTRY_LIFE)],
            fallback: Box::new(EventModification::EntersTapped),
        },
        is_self_replacement: true,
    }
}

fn token(name: &str, abilities: Abilities) -> TokenSource {
    TokenSource::Defined(Box::new(TokenDefinition {
        name: name.into(),
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        colors: vec![],
        power: Some(SIZE),
        toughness: Some(SIZE),
        keywords: Default::default(),
        abilities,
    }))
}

fn asker_token() -> TokenSource {
    let abilities = Abilities {
        static_abilities: HashMap::from([(ZoneType::Battlefield, vec![asks_as_it_enters()])]),
        ..Default::default()
    };
    token(ASKER, abilities)
}

fn greeter_card() -> CardDefinition {
    CardDefinition {
        name: GREETER.into(),
        card_types: vec![CardType::Creature],
        power: Some(SIZE),
        toughness: Some(SIZE),
        abilities: greeter_abilities(),
        ..Default::default()
    }
}

/// A double-faced creature whose back face is a Greeter.
fn two_faced_greeter() -> CardDefinition {
    CardDefinition {
        name: "Front Face".into(),
        card_types: vec![CardType::Creature],
        power: Some(SIZE),
        toughness: Some(SIZE),
        back_face: Some(Box::new(greeter_card())),
        ..Default::default()
    }
}

fn permanents_named(state: &GameState, name: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|id| state.objects[id].definition.name == name)
        .collect()
}

/// The abilities of `source` that triggered and wait or are on the stack.
fn triggers_of(state: &GameState, source: ObjectId) -> usize {
    let on_stack = state
        .stack
        .entries()
        .iter()
        .filter(|entry| {
            matches!(entry.kind, StackEntryKind::Ability { source_id, .. } if source_id == source)
        })
        .count();
    triggers_from(state, source) + on_stack
}

fn greetings(state: &GameState) -> usize {
    permanents_named(state, GREETER)
        .into_iter()
        .map(|greeter| triggers_of(state, greeter))
        .sum()
}

fn your_creatures() -> TargetSpec {
    TargetSpec::Each(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![],
    })
}

fn decline(state: &mut GameState) {
    resolve_choice(state, ALICE, DecisionAnswer::YesNo(false)).unwrap();
}

fn attack_bob(state: &mut GameState) {
    let decision = state.pending_decision.as_ref().expect("the attack target");
    let DecisionKind::ChooseMode { options, .. } = &decision.kind else {
        panic!("expected a choice of what the token attacks");
    };
    let bob = options
        .iter()
        .position(|option| option == ATTACK_BOB)
        .expect("Bob can be attacked") as u32;
    resolve_choice(state, ALICE, DecisionAnswer::Modes(vec![bob])).unwrap();
}

// CR 603.6a: the tokens of one effect enter at the same time. A token that
// asks its controller a question as it enters does not end the effect.
#[test]
fn the_tokens_after_one_that_waits_on_a_choice_are_still_created() {
    let mut state = main_phase_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![],
    );
    let effect = Effect::CreateToken {
        token: asker_token(),
        count: Value::Constant(THREE_TOKENS),
        player: PlayerSpec::Controller,
    };
    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    for _ in 0..THREE_TOKENS {
        assert!(state.simultaneous_entry.is_some());
        assert_eq!(triggers_of(&state, watcher), 0);
        decline(&mut state);
    }

    let tokens = permanents_named(&state, ASKER);
    assert_eq!(tokens.len(), THREE_TOKENS as usize);
    assert!(tokens.iter().all(|token| state.objects[token].tapped));
    assert!(state.simultaneous_entry.is_none());
    assert_eq!(triggers_of(&state, watcher), THREE_TOKENS as usize);
}

// CR 104.3a, 603.6a: a player may concede while a permanent of that player
// waits to enter. The group it waits in is finished with the choice.
#[test]
fn a_concede_that_drops_the_choice_of_an_entering_token_finishes_the_group() {
    let mut state = main_phase_game();
    let effect = Effect::CreateToken {
        token: asker_token(),
        count: Value::Constant(TWO_TOKENS),
        player: PlayerSpec::Controller,
    };
    cast_and_resolve(&mut state, effect, vec![]).unwrap();
    assert!(state.simultaneous_entry.is_some());

    concede(&mut state, ALICE).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.simultaneous_entry.is_none());
}

// CR 508.4, 603.6a: tokens that one effect puts onto the battlefield
// attacking enter at the same time, so each sees the other enter.
#[test]
fn tokens_that_enter_attacking_see_each_other_enter() {
    let mut state = main_phase_game();
    state.combat = Some(CombatState::default());
    let effect = Effect::CreateTokenAttacking {
        token: token(GREETER, greeter_abilities()),
        count: Value::Constant(TWO_TOKENS),
        player: PlayerSpec::Controller,
    };
    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    attack_bob(&mut state);
    assert!(state.simultaneous_entry.is_some());
    attack_bob(&mut state);

    assert!(state.simultaneous_entry.is_none());
    let tokens = permanents_named(&state, GREETER);
    assert_eq!(tokens.len(), TWO_TOKENS as usize);
    assert!(tokens
        .iter()
        .all(|token| state.objects[token].tapped && state.objects[token].controller() == ALICE));
    assert_eq!(state.combat.as_ref().unwrap().attackers.len(), tokens.len());
    assert_eq!(greetings(&state), SEEN_BY_TWO);
}

// CR 603.6a, 603.7: the cards that one effect exiled return in one delayed
// triggered ability, at the same time.
#[test]
fn cards_exiled_until_the_end_step_return_together() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, greeter_card());
    on_battlefield(&mut state, ALICE, greeter_card());
    let exile = BlinkEffect::ExileUntilEndStep {
        target: your_creatures(),
        reward_source: false,
    };
    let source = cast_and_resolve(&mut state, exile.into(), vec![]).unwrap();
    assert!(permanents_named(&state, GREETER).is_empty());
    let [delayed] = state.continuous_effects.delayed_triggers() else {
        panic!("expected one delayed return for both cards");
    };

    let returns = delayed.effect.clone();
    push_ability(&mut state, ALICE, source, returns, vec![]);
    pass_all(&mut state).unwrap();

    assert_eq!(permanents_named(&state, GREETER).len(), SEEN_BY_TWO);
    assert!(state.simultaneous_entry.is_none());
    assert_eq!(greetings(&state), SEEN_BY_TWO);
}

// CR 603.6a, 712.14a: the cards that one effect exiles and returns
// transformed enter at the same time.
#[test]
fn cards_that_return_transformed_enter_together() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, two_faced_greeter());
    on_battlefield(&mut state, ALICE, two_faced_greeter());
    let effect = ExtendedEffect::ExileAndReturnTransformed {
        target: your_creatures(),
    };

    cast_and_resolve(&mut state, effect.into(), vec![]).unwrap();

    assert_eq!(permanents_named(&state, GREETER).len(), SEEN_BY_TWO);
    assert!(state.simultaneous_entry.is_none());
    assert_eq!(greetings(&state), SEEN_BY_TWO);
}

// CR 614.12: a land that an effect puts onto the battlefield tapped stays
// tapped whether or not its controller pays, so the payment is not offered.
#[test]
fn a_land_put_onto_the_battlefield_tapped_offers_no_payment_to_enter_untapped() {
    let mut state = main_phase_game();
    let land = in_hand(&mut state, ALICE, registered(SHOCK_LAND));
    let before = life(&state, ALICE);

    let entry = enter_battlefield_under_tapped(&mut state, land, ALICE, None, true).unwrap();

    assert_eq!(entry, Entry::Entered);
    assert!(state.pending_decision.is_none());
    assert!(state.objects[&land].tapped);
    assert_eq!(life(&state, ALICE), before);
}
