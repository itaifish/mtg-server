use crate::cards::card_by_name;
use crate::engine::actions::activate_ability;
use crate::engine::actions::combat::declare_attackers;
use crate::engine::actions::tests_support::{
    main_phase_game, on_battlefield, pass_all, ALICE, BOB,
};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::add_creature;
use crate::game::state::{AttackTarget, AttackerInfo, GameState};

const TAMIYO: &str = "Tamiyo, Inquisitive Student";
const PLUS_TWO: usize = 0;
const ALICE_INDEX: usize = 0;
const BOB_INDEX: usize = 1;
const BEAR_POWER: i32 = 2;
const REDUCED_POWER: i32 = 1;
const LOYALTY: u32 = 4;

fn seasoned_scholar() -> CardDefinition {
    card_by_name(TAMIYO)
        .unwrap()
        .back_face
        .as_deref()
        .unwrap()
        .clone()
}

/// Alice controls Tamiyo, Seasoned Scholar and resolves her +2.
fn game_after_plus_two() -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    let tamiyo = on_battlefield(&mut state, ALICE, seasoned_scholar());
    activate_ability(&mut state, ALICE, tamiyo, PLUS_TWO, vec![], &[]).unwrap();
    while !state.stack.is_empty() {
        pass_all(&mut state).unwrap();
    }
    (state, tamiyo)
}

fn attack(state: &mut GameState, attacker_index: usize, attacker: ObjectId, target: AttackTarget) {
    state.active_player_index = attacker_index;
    state.priority_index = attacker_index;
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let player = state.players[attacker_index].id.clone();
    declare_attackers(
        state,
        &player,
        vec![AttackerInfo {
            object_id: attacker,
            target,
        }],
    )
    .unwrap();
    while !state.stack.is_empty() {
        pass_all(state).unwrap();
    }
}

fn power(state: &GameState, object_id: ObjectId) -> i32 {
    state.effective_card(object_id).unwrap().power.unwrap()
}

fn planeswalker(state: &mut GameState, controller: &str) -> ObjectId {
    on_battlefield(
        state,
        controller,
        CardDefinition {
            name: "Test Planeswalker".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(LOYALTY),
            ..Default::default()
        },
    )
}

#[test]
fn a_creature_that_attacks_the_controller_of_the_effect_gets_smaller() {
    let (mut state, _) = game_after_plus_two();
    let bear = add_creature(&mut state, BOB, BEAR_POWER, BEAR_POWER);

    attack(
        &mut state,
        BOB_INDEX,
        bear,
        AttackTarget::Player(ALICE.to_string()),
    );

    assert_eq!(power(&state, bear), REDUCED_POWER);
}

#[test]
fn a_creature_that_attacks_a_planeswalker_of_that_player_gets_smaller() {
    let (mut state, tamiyo) = game_after_plus_two();
    let bear = add_creature(&mut state, BOB, BEAR_POWER, BEAR_POWER);

    attack(
        &mut state,
        BOB_INDEX,
        bear,
        AttackTarget::Planeswalker(tamiyo),
    );

    assert_eq!(power(&state, bear), REDUCED_POWER);
}

#[test]
fn a_creature_that_attacks_the_other_player_keeps_its_power() {
    let (mut state, _) = game_after_plus_two();
    let bear = add_creature(&mut state, ALICE, BEAR_POWER, BEAR_POWER);

    attack(
        &mut state,
        ALICE_INDEX,
        bear,
        AttackTarget::Player(BOB.to_string()),
    );

    assert_eq!(power(&state, bear), BEAR_POWER);
}

#[test]
fn a_creature_that_attacks_a_planeswalker_of_the_other_player_keeps_its_power() {
    let (mut state, _) = game_after_plus_two();
    let bear = add_creature(&mut state, ALICE, BEAR_POWER, BEAR_POWER);
    let bobs_planeswalker = planeswalker(&mut state, BOB);

    attack(
        &mut state,
        ALICE_INDEX,
        bear,
        AttackTarget::Planeswalker(bobs_planeswalker),
    );

    assert_eq!(power(&state, bear), BEAR_POWER);
}

// CR 603.2: the planeswalker belongs to the player who controls it as the
// creature attacks.
#[test]
fn a_planeswalker_that_changed_controller_counts_for_the_player_who_controls_it_now() {
    let (mut state, _) = game_after_plus_two();
    let bear = add_creature(&mut state, BOB, BEAR_POWER, BEAR_POWER);
    let stolen = planeswalker(&mut state, BOB);
    state.objects.get_mut(&stolen).unwrap().controller = Some(ALICE.to_string());

    attack(
        &mut state,
        BOB_INDEX,
        bear,
        AttackTarget::Planeswalker(stolen),
    );

    assert_eq!(power(&state, bear), REDUCED_POWER);
}
