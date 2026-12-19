use super::tests_support::{attack_bob, game, life, permanent, resolve, ALICE};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::TriggerEvent;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::GameState;

const BEARS: &str = "Grizzly Bears";
const BEGINNING_GAIN: u32 = 1;
const END_GAIN: u32 = 2;
const SKIPPED: [Phase; 3] = [
    Phase::Combat(CombatStep::DeclareBlockers),
    Phase::Combat(CombatStep::FirstStrikeDamage),
    Phase::Combat(CombatStep::CombatDamage),
];

fn gain_life_at(state: &mut GameState, step: CombatStep, amount: u32) {
    let source = permanent(state, ALICE, BEARS);
    state.continuous_effects.add_delayed_trigger(
        source,
        ALICE,
        TriggerEvent::PhaseStarted {
            phase: Phase::Combat(step),
        },
        vec![],
        Effect::GainLife {
            amount: Value::Constant(amount),
            player: PlayerSpec::Controller,
        },
        "gain life",
    );
}

/// Both players pass until the postcombat main phase, and returns every
/// step the game was in on the way.
fn pass_to_postcombat_main(state: &mut GameState) -> Vec<Phase> {
    let mut steps = vec![state.phase];
    while state.phase != Phase::PostcombatMain {
        resolve(state);
        steps.push(state.phase);
    }
    steps
}

// CR 508.8, 511.2
#[test]
fn a_combat_with_no_attackers_skips_blockers_and_damage_and_keeps_its_triggers() {
    let mut state = game();
    let before = life(&state, ALICE);
    gain_life_at(&mut state, CombatStep::BeginningOfCombat, BEGINNING_GAIN);
    gain_life_at(&mut state, CombatStep::EndOfCombat, END_GAIN);

    let steps = pass_to_postcombat_main(&mut state);

    assert!(
        steps.contains(&Phase::Combat(CombatStep::DeclareAttackers)),
        "{steps:?}"
    );
    assert!(
        steps.contains(&Phase::Combat(CombatStep::EndOfCombat)),
        "{steps:?}"
    );
    assert!(
        !steps.iter().any(|step| SKIPPED.contains(step)),
        "{steps:?}"
    );
    let gained = i32::try_from(BEGINNING_GAIN + END_GAIN).unwrap();
    assert_eq!(life(&state, ALICE), before + gained);
}

#[test]
fn the_log_names_no_skipped_step() {
    let mut state = game();

    pass_to_postcombat_main(&mut state);

    let log: Vec<String> = state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect();
    assert!(
        !log.iter()
            .any(|entry| entry.ends_with("declare blockers step")
                || entry.ends_with("combat damage step")),
        "{log:?}"
    );
}

// CR 508.8
#[test]
fn a_declared_attacker_brings_the_declare_blockers_step() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    attack_bob(&mut state, &[bears]);

    resolve(&mut state);

    assert_eq!(state.phase, Phase::Combat(CombatStep::DeclareBlockers));
}

// CR 508.8, 506.4: the attacker left combat, but a creature was declared
// as an attacker.
#[test]
fn an_attacker_that_leaves_combat_still_brings_the_declare_blockers_step() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    attack_bob(&mut state, &[bears]);
    state.send_to_graveyard(bears);

    resolve(&mut state);

    assert_eq!(state.phase, Phase::Combat(CombatStep::DeclareBlockers));
}
