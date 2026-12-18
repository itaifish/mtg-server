use super::check;
use crate::engine::actions::tests_support::{
    cast_and_resolve, chosen, creature, in_hand, land, life, main_phase_game, on_battlefield,
    pass_all, registered, with_trigger, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, concede, play_land, resolve_choice};
use crate::engine::legal_actions::for_player;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::TriggerEvent;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::stack_library;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState, GameStatus};

const BELCHER: &str = "Goblin Charbelcher";
const BOLT: &str = "Lightning Bolt";
const RAGAVAN: &str = "Ragavan, Nimble Pilferer";
const FOUNDRY: &str = "Sacred Foundry";
const BELCH: usize = 0;
const BELCH_MANA: u32 = 3;
/// Fewer than the nonland cards Goblin Charbelcher reveals.
const LOW_LIFE: i32 = 2;
const NO_LIFE: i32 = 0;
const STARTING_LIFE: u32 = 20;
const ONE: u32 = 1;
const FIRST_TARGET: usize = 0;
const TEST_POWER: i32 = 2;
const HAND_SIZE: usize = 2;
const LIFE_GAIN: u32 = 3;

fn discard_one() -> Effect {
    Effect::Discard {
        count: Value::Constant(ONE),
        player: PlayerSpec::Controller,
    }
}

fn bob_loses_all_life() -> Effect {
    Effect::LoseLife {
        amount: Value::Constant(STARTING_LIFE),
        player: PlayerSpec::Opponent,
    }
}

fn end_the_turn() -> Effect {
    ControlEffect::EndTheTurnIfYours.into()
}

fn hand_size(state: &GameState, player_id: &str) -> usize {
    state.player_zones[player_id].hand.len()
}

fn alice_holds_two_cards(state: &mut GameState) {
    for _ in 0..HAND_SIZE {
        in_hand(state, ALICE, land());
    }
}

/// Alice activates Goblin Charbelcher at Bob with three nonland cards and
/// no land in her library, and both players pass.
fn belch_at_bob(state: &mut GameState) {
    let belcher = on_battlefield(state, ALICE, registered(BELCHER));
    stack_library(state, ALICE, &[BOLT, BOLT, BOLT]);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Colorless, BELCH_MANA);
    let payment = SymbolPayment {
        paid_with: vec![ManaType::Colorless; BELCH_MANA as usize],
    };
    activate_ability(
        state,
        ALICE,
        belcher,
        BELCH,
        vec![SpellTarget::Player(BOB.into())],
        &[payment],
    )
    .unwrap();
    pass_all(state).unwrap();
}

fn assert_over_with_nothing_waiting(state: &GameState) {
    assert_eq!(state.status, GameStatus::Finished);
    assert!(state.pending_decision.is_none());
    assert!(state.pending_triggers.is_empty());
    assert!(state.pending_zone_changes.is_empty());
    assert!(for_player(state, ALICE).is_empty());
    assert!(for_player(state, BOB).is_empty());
}

#[test]
fn a_charbelcher_that_does_not_end_the_game_asks_for_the_bottom_order() {
    let mut state = main_phase_game();

    belch_at_bob(&mut state);

    assert_eq!(state.status, GameStatus::InProgress);
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert!(matches!(decision.kind, DecisionKind::OrderObjects { .. }));
}

// CR 104.1, 104.3b: the game ends when Bob loses, so Alice is not asked to
// order the cards Goblin Charbelcher revealed.
#[test]
fn a_lethal_charbelcher_leaves_no_order_decision() {
    let mut state = main_phase_game();
    state.get_player_mut(BOB).unwrap().life_total = LOW_LIFE;

    belch_at_bob(&mut state);

    assert!(state.get_player(BOB).unwrap().has_lost);
    assert_over_with_nothing_waiting(&state);
}

#[test]
fn a_discard_that_does_not_end_the_game_asks_which_card() {
    let mut state = main_phase_game();
    alice_holds_two_cards(&mut state);

    cast_and_resolve(&mut state, discard_one(), vec![]).unwrap();

    assert_eq!(state.status, GameStatus::InProgress);
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert!(matches!(decision.kind, DecisionKind::ChooseObjects { .. }));
}

// CR 104.1, 104.3b: Bob loses while the spell that made him lose still
// waits on a card for Alice to discard.
#[test]
fn a_player_who_loses_mid_resolution_leaves_no_choose_objects_decision() {
    let mut state = main_phase_game();
    alice_holds_two_cards(&mut state);
    let spell = Effect::Sequence(vec![bob_loses_all_life(), discard_one()]);

    cast_and_resolve(&mut state, spell, vec![]).unwrap();

    assert!(state.get_player(BOB).unwrap().has_lost);
    assert_over_with_nothing_waiting(&state);
}

// CR 104.1, 104.3a: a concession that ends the game drops the choice the
// winner had to make.
#[test]
fn a_concession_that_ends_the_game_drops_the_decision_of_the_winner() {
    let mut state = main_phase_game();
    alice_holds_two_cards(&mut state);
    cast_and_resolve(&mut state, discard_one(), vec![]).unwrap();
    assert!(state.pending_decision.is_some());

    concede(&mut state, BOB).unwrap();

    assert_over_with_nothing_waiting(&state);
}

// CR 104.1, 603.3d: an ability that triggered as Bob lost is not put on the
// stack, so Alice is not asked for its target.
#[test]
fn an_ability_that_triggered_as_the_game_ended_asks_for_no_target() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, creature(TEST_POWER, TEST_POWER));
    on_battlefield(&mut state, ALICE, creature(TEST_POWER, TEST_POWER));
    let ping = Effect::DealDamage {
        amount: Value::Constant(ONE),
        target: chosen(FIRST_TARGET, TargetKind::Creature),
    };
    on_battlefield(
        &mut state,
        ALICE,
        with_trigger(TriggerEvent::LifeLost, ping),
    );

    cast_and_resolve(&mut state, bob_loses_all_life(), vec![]).unwrap();

    assert_over_with_nothing_waiting(&state);
    assert!(state.stack.is_empty());
}

// CR 104.1, 704.5j: the check that ends the game does not go on to ask
// Alice which of her two Ragavans stays.
#[test]
fn the_check_that_ends_the_game_does_not_ask_the_legend_rule() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, registered(RAGAVAN));
    on_battlefield(&mut state, ALICE, registered(RAGAVAN));
    state.get_player_mut(BOB).unwrap().life_total = NO_LIFE;

    assert!(check(&mut state));

    assert_over_with_nothing_waiting(&state);
}

// CR 104.1, 305.2: Sacred Foundry waits in the hand on whether Alice pays
// 2 life, and the land play ends with the game.
#[test]
fn a_land_that_waits_on_an_entry_choice_stops_waiting_when_the_game_ends() {
    let mut state = main_phase_game();
    let foundry = in_hand(&mut state, ALICE, registered(FOUNDRY));
    play_land(&mut state, ALICE, foundry).unwrap();
    assert_eq!(state.land_play, Some(foundry));

    concede(&mut state, BOB).unwrap();

    assert_over_with_nothing_waiting(&state);
    assert_eq!(state.land_play, None);
}

// CR 104.1, 603.6a
#[test]
fn a_group_of_permanents_entering_together_is_closed_when_the_game_ends() {
    let mut state = main_phase_game();
    alice_holds_two_cards(&mut state);
    cast_and_resolve(&mut state, discard_one(), vec![]).unwrap();
    state.begin_simultaneous_entry();

    concede(&mut state, BOB).unwrap();

    assert_over_with_nothing_waiting(&state);
    assert!(state.simultaneous_entry.is_none());
}

// CR 608.2m: the spell that ended the turn left the stack and still
// resolves fully, so Alice is asked which card she discards.
#[test]
fn a_spell_that_ends_the_turn_and_not_the_game_asks_for_the_later_discard() {
    let mut state = main_phase_game();
    alice_holds_two_cards(&mut state);
    let spell = Effect::Sequence(vec![end_the_turn(), discard_one()]);

    cast_and_resolve(&mut state, spell, vec![]).unwrap();

    assert_eq!(state.status, GameStatus::InProgress);
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert!(matches!(decision.kind, DecisionKind::ChooseObjects { .. }));
}

// CR 723.1c, 104.1: the check of the effect that ends the turn ends the
// game, so the discard after it asks Alice for no card.
#[test]
fn a_game_that_ends_as_the_turn_ends_leaves_no_decision_of_a_later_effect() {
    let mut state = main_phase_game();
    alice_holds_two_cards(&mut state);
    let spell = Effect::Sequence(vec![bob_loses_all_life(), end_the_turn(), discard_one()]);

    cast_and_resolve(&mut state, spell, vec![]).unwrap();

    assert!(state.get_player(BOB).unwrap().has_lost);
    assert_over_with_nothing_waiting(&state);
    assert_eq!(hand_size(&state, ALICE), HAND_SIZE);
}

// CR 104.1: the game has ended, so the effect after the one that ended the
// turn gives Alice no life.
#[test]
fn a_game_that_ends_as_the_turn_ends_applies_no_later_effect() {
    let mut state = main_phase_game();
    let gain = Effect::GainLife {
        amount: Value::Constant(LIFE_GAIN),
        player: PlayerSpec::Controller,
    };
    let spell = Effect::Sequence(vec![bob_loses_all_life(), end_the_turn(), gain]);

    cast_and_resolve(&mut state, spell, vec![]).unwrap();

    assert_over_with_nothing_waiting(&state);
    assert_eq!(life(&state, ALICE), STARTING_LIFE as i32);
}

// CR 723.1c, 104.1: the resolution that Alice's first discard resumes ends
// the game, so the second discard asks her for no card.
#[test]
fn a_resumed_resolution_that_ends_the_game_leaves_no_decision_of_a_later_effect() {
    let mut state = main_phase_game();
    alice_holds_two_cards(&mut state);
    let discarded = in_hand(&mut state, ALICE, land());
    let spell = Effect::Sequence(vec![
        discard_one(),
        bob_loses_all_life(),
        end_the_turn(),
        discard_one(),
    ]);
    cast_and_resolve(&mut state, spell, vec![]).unwrap();
    assert!(state.pending_decision.is_some());

    let answer = DecisionAnswer::Objects(vec![SpellTarget::Object(discarded)]);
    resolve_choice(&mut state, ALICE, answer).unwrap();

    assert!(state.get_player(BOB).unwrap().has_lost);
    assert_over_with_nothing_waiting(&state);
    assert_eq!(hand_size(&state, ALICE), HAND_SIZE);
}
