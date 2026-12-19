use super::combat::{declare_attackers, declare_blockers};
use super::tests_extended_effects::{gain_life, STARTING_LIFE};
use super::tests_support::{
    cast_and_resolve, chosen, creature, life, main_phase_game, object_targets, on_battlefield,
    pass_all, ALICE, BOB,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::{Effect, Filter, TargetKind, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_watcher, triggers_from};
use crate::game::state::{AttackTarget, AttackerInfo};
use crate::game::zone::ZoneType;

#[test]
fn a_dies_watcher_triggers_for_a_creature_and_not_for_another_permanent() {
    let mut state = main_phase_game();
    let dies = TriggerEvent::ZoneTransition {
        from: ZoneType::Battlefield,
        to: ZoneType::Graveyard,
    };
    let is_creature = TriggerFilter::ObjectMatches(vec![Filter::Extended(
        ExtendedFilter::CardType(CardType::Creature),
    )]);
    let watcher = add_watcher(&mut state, ALICE, dies, vec![is_creature]);
    let victim = on_battlefield(&mut state, BOB, creature(1, 1));
    let enchantment = on_battlefield(
        &mut state,
        BOB,
        CardDefinition {
            card_types: vec![CardType::Enchantment],
            ..Default::default()
        },
    );
    let damage = Effect::DealDamage {
        amount: Value::Constant(1),
        target: chosen(0, TargetKind::Creature),
    };

    cast_and_resolve(&mut state, damage, object_targets(&[victim])).unwrap();
    assert_eq!(state.stack.len(), 1);
    pass_all(&mut state).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 1);

    state.send_to_graveyard(enchantment);
    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn one_or_more_creatures_dealing_combat_damage_triggers_once_in_a_real_combat() {
    let mut state = main_phase_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::DamageDealt,
        vec![
            TriggerFilter::IsCombatDamage,
            TriggerFilter::DamageTargetIsPlayer,
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::OncePerStep,
        ],
    );
    let attackers: Vec<AttackerInfo> = (0..2)
        .map(|_| AttackerInfo {
            object_id: on_battlefield(&mut state, ALICE, creature(2, 2)),
            target: AttackTarget::Player(BOB.into()),
        })
        .collect();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);

    declare_attackers(&mut state, ALICE, attackers).unwrap();
    pass_all(&mut state).unwrap();
    declare_blockers(&mut state, BOB, vec![]).unwrap();
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, BOB), STARTING_LIFE - 4);
    assert_eq!(state.stack.len(), 1);
    assert_eq!(state.stack.entries()[0].source_id(), watcher);
}

#[test]
fn a_whenever_you_gain_life_ability_triggers_for_each_life_gain() {
    let mut state = main_phase_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::LifeGained,
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
    );

    cast_and_resolve(
        &mut state,
        Effect::Sequence(vec![gain_life(1), gain_life(1)]),
        vec![],
    )
    .unwrap();

    assert_eq!(state.stack.len(), 2);
    assert!(state
        .stack
        .entries()
        .iter()
        .all(|entry| entry.source_id() == watcher));
}
