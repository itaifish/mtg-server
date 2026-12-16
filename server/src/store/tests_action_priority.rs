//! The automatic pass after a cast or an activation that a client sends
//! without `holdPriority`.

use super::action::{pass_unless_held, GameAction, LoggedAction};
use crate::engine::actions::combat::MUST_ATTACK;
use crate::engine::actions::legality::DECLARATIONS_FIRST;
use crate::engine::actions::tests_support::{
    assert_illegal, in_hand, main_phase_game, registered, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::add_creature;
use crate::game::state::{AttackTarget, AttackerInfo, GameState};

const PLOT: usize = 0;
const PLOT_COST: u32 = 2;
const BOLT_COST: u32 = 1;
const KEYWORD_INSTANCES: u32 = 1;

fn apply(state: &mut GameState, action: GameAction) {
    LoggedAction::new(ALICE, action)
        .apply(state)
        .expect("the action is legal");
}

fn add_red_mana(state: &mut GameState, amount: u32) {
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, amount);
}

fn plot(object_id: ObjectId) -> GameAction {
    let one_red = SymbolPayment {
        paid_with: vec![ManaType::Red],
    };
    GameAction::ActivateAbility {
        object_id,
        ability_index: PLOT,
        targets: vec![],
        payment: vec![one_red.clone(), one_red],
        hold_priority: false,
    }
}

/// Alice casts a new Lightning Bolt from her hand at Bob.
fn bolt_bob(state: &mut GameState, hold_priority: bool) -> GameAction {
    let bolt = in_hand(state, ALICE, registered("Lightning Bolt"));
    add_red_mana(state, BOLT_COST);
    GameAction::CastSpell {
        request: Box::new(CastRequest {
            object_id: bolt,
            targets: Some(vec![SpellTarget::Player(BOB.into())]),
            ..Default::default()
        }),
        hold_priority,
    }
}

/// Puts Alice in her declare attackers step before the declaration and
/// gives her a creature that attacks each combat if able.
fn require_an_attack(state: &mut GameState) -> ObjectId {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attacker = add_creature(state, ALICE, 2, 2);
    state
        .objects
        .get_mut(&attacker)
        .unwrap()
        .keywords
        .insert(Keyword::AttacksEachCombat, KEYWORD_INSTANCES);
    attacker
}

// CR 116.3
#[test]
fn plot_without_hold_priority_keeps_priority_in_the_main_phase() {
    let mut state = main_phase_game();
    let show_off = in_hand(&mut state, ALICE, registered("Slickshot Show-Off"));
    add_red_mana(&mut state, PLOT_COST);

    apply(&mut state, plot(show_off));

    assert!(state.is_plotted(show_off));
    assert!(state.stack.is_empty());
    assert!(state.has_priority(ALICE));
    assert_eq!(state.phase, Phase::PrecombatMain);
}

#[test]
fn a_land_is_played_after_plot_without_hold_priority() {
    let mut state = main_phase_game();
    let show_off = in_hand(&mut state, ALICE, registered("Slickshot Show-Off"));
    let mountain = in_hand(&mut state, ALICE, registered("Mountain"));
    add_red_mana(&mut state, PLOT_COST);

    apply(&mut state, plot(show_off));
    apply(
        &mut state,
        GameAction::PlayLand {
            object_id: mountain,
        },
    );

    assert!(state.battlefield.contains(&mountain));
    assert_eq!(state.phase, Phase::PrecombatMain);
}

// CR 117.3c
#[test]
fn a_cast_without_hold_priority_passes_to_the_opponent() {
    let mut state = main_phase_game();
    let cast = bolt_bob(&mut state, false);

    apply(&mut state, cast);

    assert_eq!(state.stack.len(), 1);
    assert!(state.has_priority(BOB));
}

#[test]
fn a_cast_with_hold_priority_keeps_priority() {
    let mut state = main_phase_game();
    let cast = bolt_bob(&mut state, true);

    apply(&mut state, cast);

    assert_eq!(state.stack.len(), 1);
    assert!(state.has_priority(ALICE));
}

// CR 508.1, 117.3a
#[test]
fn a_cast_before_a_required_attack_is_refused_as_too_early_and_not_as_a_missing_attack() {
    let mut state = main_phase_game();
    require_an_attack(&mut state);
    let cast = bolt_bob(&mut state, false);

    let refused = LoggedAction::new(ALICE, cast).apply(&mut state);

    assert_illegal(refused, DECLARATIONS_FIRST);
    assert!(state.stack.is_empty());
    assert!(state.has_priority(ALICE));
}

// CR 508.1d
#[test]
fn the_automatic_pass_is_skipped_while_a_creature_must_attack() {
    let mut state = main_phase_game();
    let cast = bolt_bob(&mut state, true);
    apply(&mut state, cast);
    require_an_attack(&mut state);

    pass_unless_held(&mut state, ALICE, false).expect("no pass is sent, so none is refused");

    assert!(state.combat.is_none());
    assert!(state.has_priority(ALICE));
    assert_illegal(
        LoggedAction::new(ALICE, GameAction::PassPriority).apply(&mut state),
        MUST_ATTACK,
    );
}

#[test]
fn a_cast_after_the_required_attacker_is_declared_passes_priority() {
    let mut state = main_phase_game();
    let attacker = require_an_attack(&mut state);
    apply(
        &mut state,
        GameAction::DeclareAttackers {
            attackers: vec![AttackerInfo {
                object_id: attacker,
                target: AttackTarget::Player(BOB.into()),
            }],
        },
    );
    let cast = bolt_bob(&mut state, false);

    apply(&mut state, cast);

    assert_eq!(state.stack.len(), 1);
    assert!(state.has_priority(BOB));
}
