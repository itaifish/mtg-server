use std::collections::HashMap;

use super::{collect_triggers, GameEvent, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::ability::{Abilities, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::{
    AffectedSelector, ContinuousEffect, Duration, Layer, Modification, RuleAbility,
};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedCondition, ExtendedEffect, ObjectRef, PlayerRef};
use crate::game::effect::{Condition, Effect, PlayerSpec, Value};
use crate::game::event::DamageTarget;
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::stack::StackEntry;
use crate::game::state::tests_helper::{
    add_creature, add_object, add_watcher, triggers_from, two_player_game,
};
use crate::game::state::{AttackTarget, GameState};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const CHARGE: &str = "charge";

fn gain_life() -> Effect {
    Effect::GainLife {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

fn ability(trigger: TriggerEvent, filters: Vec<TriggerFilter>, effect: Effect) -> TriggeredAbility {
    TriggeredAbility {
        trigger,
        filters,
        effect,
        needs_targets: false,
        target_optional: false,
        description: "test trigger".into(),
    }
}

fn card_with(zone: ZoneType, ability: TriggeredAbility) -> CardDefinition {
    CardDefinition {
        name: "Test Card".into(),
        card_types: vec![CardType::Creature],
        power: Some(1),
        toughness: Some(1),
        abilities: Abilities {
            triggered: HashMap::from([(zone, vec![ability])]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn end_step(state: &GameState) -> GameEvent {
    GameEvent::PhaseStarted {
        phase: Phase::Ending(EndingStep::End),
        active_player: state.active_player().id.clone(),
    }
}

fn spell_cast(object_id: ObjectId, controller: &str) -> GameEvent {
    GameEvent::SpellCast {
        object_id,
        controller: controller.into(),
    }
}

#[test]
fn a_when_you_cast_ability_triggers_from_the_stack() {
    let mut state = two_player_game();
    let definition = card_with(
        ZoneType::Stack,
        ability(
            TriggerEvent::SpellCast,
            vec![TriggerFilter::IsSelf],
            gain_life(),
        ),
    );
    let spell = add_object(&mut state, ALICE, definition.clone());
    let in_hand = add_object(&mut state, ALICE, definition);
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .hand
        .insert(in_hand);
    state.push_to_stack(StackEntry::spell(spell, ALICE, vec![], 0));

    state.emit_event(&spell_cast(spell, ALICE));

    assert_eq!(triggers_from(&state, spell), 1);
    assert_eq!(triggers_from(&state, in_hand), 0);
    assert_eq!(state.pending_triggers[0].controller, ALICE);
}

#[test]
fn a_leaves_the_battlefield_ability_triggers_for_the_permanent_that_left() {
    let mut state = two_player_game();
    let leaves = ability(
        TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::IsSelf],
        gain_life(),
    );
    let creature = add_object(&mut state, ALICE, card_with(ZoneType::Battlefield, leaves));
    state.battlefield.insert(creature);

    state.move_object(creature, ZoneType::Hand);

    // CR 603.10a: the ability looks back to the battlefield.
    assert_eq!(triggers_from(&state, creature), 1);
}

#[test]
fn a_permanent_that_lost_its_abilities_does_not_trigger() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::LifeGained, vec![]);
    state.add_continuous_effect(ContinuousEffect::new(
        watcher,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(watcher),
        Modification::RemoveAbilities,
    ));

    state.gain_life(ALICE, 1);

    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn a_delayed_ability_triggers_once_and_is_gone() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 1, 1);
    state.continuous_effects.add_delayed_trigger(
        source,
        ALICE,
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![],
        gain_life(),
        "at the beginning of the next end step",
    );

    let event = end_step(&state);
    state.emit_event(&event);
    state.emit_event(&event);

    // CR 603.7b
    assert_eq!(triggers_from(&state, source), 1);
    assert!(state.continuous_effects.delayed_triggers().is_empty());
}

#[test]
fn a_delayed_ability_waits_for_its_event() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 1, 1);
    state.continuous_effects.add_delayed_trigger(
        source,
        ALICE,
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![],
        gain_life(),
        "at the beginning of the next end step",
    );

    state.gain_life(ALICE, 1);

    assert_eq!(triggers_from(&state, source), 0);
    assert_eq!(state.continuous_effects.delayed_triggers().len(), 1);
}

#[test]
fn an_intervening_if_stops_the_trigger_when_it_is_false() {
    let mut state = two_player_game();
    let gained_life =
        TriggerFilter::InterveningIf(Condition::Extended(ExtendedCondition::GainedLifeThisTurn));
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You), gained_life],
    );

    let event = end_step(&state);
    state.emit_event(&event);
    assert_eq!(triggers_from(&state, watcher), 0);

    state.gain_life(ALICE, 2);
    state.emit_event(&event);
    assert_eq!(triggers_from(&state, watcher), 1);
    // CR 603.4: the condition is checked again as the ability resolves.
    assert!(matches!(
        state.pending_triggers[0].effect,
        Effect::Conditional { .. }
    ));
}

#[test]
fn a_one_or_more_ability_triggers_once_for_the_damage_of_one_step() {
    let mut state = two_player_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::DamageDealt,
        vec![TriggerFilter::IsCombatDamage, TriggerFilter::OncePerStep],
    );
    let first = add_creature(&mut state, ALICE, 2, 2);
    let second = add_creature(&mut state, ALICE, 2, 2);

    state.deal_damage(first, DamageTarget::Player(BOB.into()), 2, true);
    state.deal_damage(second, DamageTarget::Player(BOB.into()), 2, true);
    assert_eq!(triggers_from(&state, watcher), 1);

    // A later step is a new batch of damage.
    state.phase = Phase::PostcombatMain;
    state.deal_damage(first, DamageTarget::Player(BOB.into()), 2, true);
    assert_eq!(triggers_from(&state, watcher), 2);
}

#[test]
fn a_whenever_this_attacks_ability_needs_its_source_among_the_attackers() {
    let mut state = two_player_game();
    let attacks = ability(
        TriggerEvent::Attacks,
        vec![TriggerFilter::SourceAttacks],
        gain_life(),
    );
    let source = add_object(&mut state, ALICE, card_with(ZoneType::Battlefield, attacks));
    state.battlefield.insert(source);
    let other = add_creature(&mut state, ALICE, 1, 1);
    let attack = |attacker: ObjectId| GameEvent::Attacking {
        player_id: ALICE.into(),
        attackers: vec![(attacker, AttackTarget::Player(BOB.into()))],
    };

    state.emit_event(&attack(other));
    assert_eq!(triggers_from(&state, source), 0);

    state.emit_event(&attack(source));
    assert_eq!(triggers_from(&state, source), 1);
}

#[test]
fn a_spell_mana_value_filter_compares_with_the_counters_on_the_source() {
    let mut state = two_player_game();
    let charge = CounterType::Named(CHARGE.into());
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::SpellCast,
        vec![TriggerFilter::SpellManaValueEqualsSourceCounters(
            charge.clone(),
        )],
    );
    state
        .objects
        .get_mut(&watcher)
        .unwrap()
        .add_counters(charge, 2);
    let spell_with_cost = |state: &mut GameState, generic: u32| {
        let definition = CardDefinition {
            mana_cost: Some(ManaCost {
                symbols: vec![ManaSymbol::Generic(generic)],
            }),
            ..Default::default()
        };
        let spell = add_object(state, BOB, definition);
        state.push_to_stack(StackEntry::spell(spell, BOB, vec![], 0));
        spell
    };
    let two = spell_with_cost(&mut state, 2);
    let three = spell_with_cost(&mut state, 3);

    state.emit_event(&spell_cast(three, BOB));
    assert_eq!(triggers_from(&state, watcher), 0);

    state.emit_event(&spell_cast(two, BOB));
    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn the_effect_of_a_trigger_gets_the_object_and_the_player_of_its_event() {
    let mut state = two_player_game();
    let counter_it = ability(
        TriggerEvent::SpellCast,
        vec![],
        ExtendedEffect::CounterSpell {
            spell: ObjectRef::EventObject,
        }
        .into(),
    );
    let exile_top = ability(
        TriggerEvent::DamageDealt,
        vec![],
        ExtendedEffect::ExileTopOfLibrary {
            player: PlayerRef::EventPlayer,
            count: 1,
            may_cast: false,
        }
        .into(),
    );
    for ability in [counter_it, exile_top] {
        let source = add_object(&mut state, ALICE, card_with(ZoneType::Battlefield, ability));
        state.battlefield.insert(source);
    }
    let spell = add_object(&mut state, BOB, CardDefinition::default());

    let cast = collect_triggers(&state, &spell_cast(spell, BOB));
    let damage = collect_triggers(
        &state,
        &GameEvent::DamageDealt {
            source_id: spell,
            target: DamageTarget::Player(BOB.into()),
            amount: 1,
            is_combat: true,
        },
    );

    let Effect::Extended(counter) = &cast.triggers[0].effect else {
        panic!("expected an extended effect");
    };
    assert!(matches!(
        counter.as_ref(),
        ExtendedEffect::CounterSpell { spell: ObjectRef::Bound(id) } if *id == spell
    ));
    let Effect::Extended(exile) = &damage.triggers[0].effect else {
        panic!("expected an extended effect");
    };
    assert!(matches!(
        exile.as_ref(),
        ExtendedEffect::ExileTopOfLibrary { player: PlayerRef::Bound(player), .. } if player == BOB
    ));
}

#[test]
fn a_creature_that_enters_causes_no_trigger_under_a_torpor_effect() {
    let mut state = two_player_game();
    let enters = TriggerEvent::EntersZone {
        zone: ZoneType::Battlefield,
    };
    let watcher = add_watcher(&mut state, ALICE, enters, vec![]);
    let orb = add_object(
        &mut state,
        BOB,
        CardDefinition {
            card_types: vec![CardType::Artifact],
            abilities: Abilities {
                static_abilities: HashMap::from([(
                    ZoneType::Battlefield,
                    vec![StaticAbility::from(
                        RuleAbility::CreaturesEnteringDontTrigger,
                    )],
                )]),
                ..Default::default()
            },
            ..Default::default()
        },
    );
    state.battlefield.insert(orb);
    let creature = add_object(
        &mut state,
        ALICE,
        CardDefinition {
            card_types: vec![CardType::Creature],
            ..Default::default()
        },
    );
    let land = add_object(
        &mut state,
        ALICE,
        CardDefinition {
            card_types: vec![CardType::Land],
            ..Default::default()
        },
    );

    state.move_object(creature, ZoneType::Battlefield);
    assert_eq!(triggers_from(&state, watcher), 0);

    state.move_object(land, ZoneType::Battlefield);
    assert_eq!(triggers_from(&state, watcher), 1);
}
