use super::{BEFORE_FIRST_TURN, DECLARATIONS_FIRST};
use crate::engine::actions::tests_support::{
    assert_illegal, creature, free_spell, in_hand, main_phase_game, on_battlefield, ALICE, BOB,
};
use crate::engine::actions::{cast_spell, pass_priority};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::phases_and_steps::{BeginningStep, CombatStep, Phase};
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::{AttackTarget, AttackerInfo, CombatState, GameState};

const LIFE_GAINED: u32 = 1;

fn instant() -> CardDefinition {
    free_spell(
        CardType::Instant,
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAINED),
            player: PlayerSpec::Controller,
        },
    )
}

fn in_declare_attackers() -> GameState {
    let mut state = main_phase_game();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    state
}

fn in_declare_blockers_before_blocks() -> GameState {
    let mut state = main_phase_game();
    let attacker = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    state.combat = Some(CombatState {
        attackers: vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(BOB.into()),
        }],
        ..Default::default()
    });
    state
}

// CR 103.8, 502.4
#[test]
fn no_spell_is_cast_before_the_first_turn() {
    let mut state = two_player_game();
    state.phase = Phase::Beginning(BeginningStep::Untap);
    let spell = in_hand(&mut state, ALICE, instant());

    assert_illegal(
        cast_spell(&mut state, ALICE, spell, &[], vec![]),
        BEFORE_FIRST_TURN,
    );
}

// CR 508.1
#[test]
fn no_spell_is_cast_before_attackers_are_declared() {
    let mut state = in_declare_attackers();
    let spell = in_hand(&mut state, ALICE, instant());

    assert_illegal(
        cast_spell(&mut state, ALICE, spell, &[], vec![]),
        DECLARATIONS_FIRST,
    );
}

// CR 508.8: passing declares no attackers, so the other player may act.
#[test]
fn the_defending_player_casts_after_the_active_player_declares_no_attack() {
    let mut state = in_declare_attackers();
    let spell = in_hand(&mut state, BOB, instant());

    pass_priority(&mut state, ALICE).unwrap();

    assert!(state.combat.is_some());
    assert!(cast_spell(&mut state, BOB, spell, &[], vec![]).is_ok());
}

// CR 509.1
#[test]
fn no_spell_is_cast_before_blockers_are_declared() {
    let mut state = in_declare_blockers_before_blocks();
    let spell = in_hand(&mut state, ALICE, instant());

    assert_illegal(
        cast_spell(&mut state, ALICE, spell, &[], vec![]),
        DECLARATIONS_FIRST,
    );
}

#[test]
fn a_spell_is_cast_once_blockers_are_declared() {
    let mut state = in_declare_blockers_before_blocks();
    state.combat.as_mut().unwrap().blockers_declared = true;
    let spell = in_hand(&mut state, ALICE, instant());

    assert!(cast_spell(&mut state, ALICE, spell, &[], vec![]).is_ok());
}
