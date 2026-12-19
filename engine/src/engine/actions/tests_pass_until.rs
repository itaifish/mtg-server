use super::tests_support::{
    free_spell, in_hand, in_library, life, main_phase_game, registered, ALICE, BOB,
};
use super::{cast_spell, pass_priority, set_auto_pass};
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::{
    AttackTarget, AttackerInfo, AutoPassMode, CombatState, GameState, PassStop, PassUntil,
};

const STARTING_LIFE: i32 = 20;
const LIFE_PER_SPELL: u32 = 1;
const LIBRARY_CARDS: usize = 10;
const MANA_COLOR_CARD: &str = "Manamorphose";
const ATTACKER_ID: ObjectId = 999;

fn gain_life_spell(state: &mut GameState, owner: &str) -> ObjectId {
    in_hand(
        state,
        owner,
        free_spell(
            CardType::Instant,
            Effect::GainLife {
                amount: Value::Constant(LIFE_PER_SPELL),
                player: PlayerSpec::Controller,
            },
        ),
    )
}

/// Casts a free spell for `player_id`, who keeps priority after it.
fn cast(state: &mut GameState, player_id: &str, spell: ObjectId) {
    cast_spell(state, player_id, spell, &[], vec![]).unwrap();
}

fn pass_until(state: &mut GameState, player_id: &str, stop: PassStop) {
    let mode = AutoPassMode::Until(PassUntil::new(stop, state));
    set_auto_pass(state, player_id, mode).unwrap();
}

fn mode_of(state: &GameState, player_id: &str) -> AutoPassMode {
    state.get_player(player_id).unwrap().auto_pass.clone()
}

/// Alice's first main phase, with cards in both libraries so that new turns can draw.
fn game() -> GameState {
    let mut state = main_phase_game();
    for player_id in [ALICE, BOB] {
        in_library(&mut state, player_id, LIBRARY_CARDS);
    }
    state
}

#[test]
fn passing_until_the_stack_is_empty_resolves_every_spell_of_the_player() {
    let mut state = game();
    let first = gain_life_spell(&mut state, ALICE);
    let second = gain_life_spell(&mut state, ALICE);
    cast(&mut state, ALICE, first);
    cast(&mut state, ALICE, second);

    pass_until(&mut state, ALICE, PassStop::StackEmpty);
    pass_priority(&mut state, BOB).unwrap();
    pass_priority(&mut state, BOB).unwrap();

    assert!(state.stack.is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
    assert_eq!(state.priority_player().id, ALICE);
    assert_eq!(mode_of(&state, ALICE), AutoPassMode::None);
}

#[test]
fn two_players_passing_until_the_stack_is_empty_resolve_it_in_one_action() {
    let mut state = game();
    let first = gain_life_spell(&mut state, ALICE);
    let second = gain_life_spell(&mut state, ALICE);
    cast(&mut state, ALICE, first);
    cast(&mut state, ALICE, second);

    pass_until(&mut state, BOB, PassStop::StackEmpty);
    pass_until(&mut state, ALICE, PassStop::StackEmpty);

    assert!(state.stack.is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
    assert_eq!(state.phase, Phase::PrecombatMain);
    assert_eq!(mode_of(&state, ALICE), AutoPassMode::None);
    assert_eq!(mode_of(&state, BOB), AutoPassMode::None);
}

#[test]
fn a_spell_already_on_the_stack_does_not_stop_the_passing() {
    let mut state = game();
    pass_priority(&mut state, ALICE).unwrap();
    let response = gain_life_spell(&mut state, BOB);
    cast(&mut state, BOB, response);
    pass_priority(&mut state, BOB).unwrap();

    pass_until(&mut state, ALICE, PassStop::StackEmpty);

    assert!(state.stack.is_empty());
    assert_eq!(life(&state, BOB), STARTING_LIFE + 1);
    assert_eq!(mode_of(&state, ALICE), AutoPassMode::None);
}

#[test]
fn a_new_spell_of_an_opponent_stops_the_passing() {
    let mut state = game();
    pass_until(&mut state, ALICE, PassStop::EndOfTurn);
    assert_eq!(state.priority_player().id, BOB);

    let response = gain_life_spell(&mut state, BOB);
    cast(&mut state, BOB, response);
    pass_priority(&mut state, BOB).unwrap();

    assert_eq!(state.priority_player().id, ALICE);
    assert_eq!(state.stack.entries().len(), 1);
    assert_eq!(mode_of(&state, ALICE), AutoPassMode::None);
}

#[test]
fn a_decision_of_the_player_stops_the_passing() {
    let mut state = game();
    let effect = registered(MANA_COLOR_CARD).spell_effect.unwrap();
    let spell = in_hand(&mut state, ALICE, free_spell(CardType::Instant, effect));
    cast(&mut state, ALICE, spell);

    pass_until(&mut state, ALICE, PassStop::StackEmpty);
    pass_priority(&mut state, BOB).unwrap();

    let decision = state.pending_decision.as_ref().expect("a color choice");
    assert_eq!(decision.player_id, ALICE);
    assert_eq!(mode_of(&state, ALICE), AutoPassMode::None);
}

#[test]
fn passing_until_end_of_turn_stops_in_the_next_turn() {
    let mut state = game();
    let turn = state.turn_number;

    pass_until(&mut state, BOB, PassStop::EndOfTurn);
    pass_until(&mut state, ALICE, PassStop::EndOfTurn);

    assert_eq!(state.turn_number, turn + 1);
    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Upkeep));
    assert_eq!(state.active_player().id, BOB);
    assert_eq!(mode_of(&state, BOB), AutoPassMode::None);
}

#[test]
fn passing_until_the_next_turn_of_the_player_passes_through_the_turn_of_the_opponent() {
    let mut state = game();
    let turn = state.turn_number;

    pass_until(&mut state, ALICE, PassStop::NextTurn);
    pass_until(&mut state, BOB, PassStop::NextTurn);
    assert_eq!(state.turn_number, turn + 1);
    assert_eq!(mode_of(&state, BOB), AutoPassMode::None);
    while state.turn_number == turn + 1 {
        pass_priority(&mut state, BOB).unwrap();
    }

    assert_eq!(state.turn_number, turn + 2);
    assert_eq!(state.active_player().id, ALICE);
    assert_eq!(state.priority_player().id, ALICE);
    assert_eq!(mode_of(&state, ALICE), AutoPassMode::None);
}

fn attack_on(target: AttackTarget) -> CombatState {
    CombatState {
        attackers: vec![AttackerInfo {
            object_id: ATTACKER_ID,
            target,
        }],
        ..Default::default()
    }
}

#[test]
fn a_new_attack_on_the_player_stops_the_passing() {
    let mut state = game();
    let pass = PassUntil::new(PassStop::NextTurn, &state);

    state.combat = Some(attack_on(AttackTarget::Player(ALICE.into())));

    assert!(!pass.keeps_passing(&state, ALICE));
    assert!(pass.keeps_passing(&state, BOB));
}

#[test]
fn an_attack_under_way_when_the_stop_was_chosen_does_not_stop_the_passing() {
    let mut state = game();
    state.combat = Some(attack_on(AttackTarget::Player(ALICE.into())));

    let pass = PassUntil::new(PassStop::EndOfTurn, &state);

    assert!(pass.keeps_passing(&state, ALICE));
}
