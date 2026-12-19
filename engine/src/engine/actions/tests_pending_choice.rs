use super::legality::{CHOICE_PENDING, LAND_ALREADY_PLAYED};
use super::tests_support::{
    assert_illegal, creature, in_hand, land, main_phase_game, on_battlefield, ALICE, BOB,
};
use super::{activate_mana_ability, cast_spell, concede, pass_priority, play_land, resolve_choice};
use crate::game::ability::MOUNTAIN;
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::state::tests_helper::add_to_hand;
use crate::game::state::{GameState, Player};

const SHOCK_LAND: &str = "Sacred Foundry";
const CAROL: &str = "carol";
const FIRST_ABILITY: usize = 0;

/// Alice played a shock land and has not answered whether she pays life.
fn game_with_pending_decision() -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    let shock_land = add_to_hand(&mut state, SHOCK_LAND, ALICE);
    play_land(&mut state, ALICE, shock_land).unwrap();
    assert!(state.pending_decision.is_some());
    (state, shock_land)
}

fn mountain() -> CardDefinition {
    CardDefinition {
        name: MOUNTAIN.into(),
        card_types: vec![CardType::Land],
        subtypes: vec![MOUNTAIN.into()],
        ..Default::default()
    }
}

#[test]
fn a_land_that_waits_for_a_choice_is_not_played_yet() {
    let (state, shock_land) = game_with_pending_decision();

    assert!(state.is_in_hand(ALICE, shock_land));
    assert_eq!(state.lands_played_this_turn, 0);
}

#[test]
fn answering_the_choice_counts_the_land_play() {
    let (mut state, shock_land) = game_with_pending_decision();
    let second_land = in_hand(&mut state, ALICE, land());

    resolve_choice(&mut state, ALICE, false).unwrap();

    assert!(state.battlefield.contains(&shock_land));
    assert_eq!(state.lands_played_this_turn, 1);
    assert_illegal(
        play_land(&mut state, ALICE, second_land),
        LAND_ALREADY_PLAYED,
    );
}

#[test]
fn a_pending_decision_blocks_a_second_land() {
    let (mut state, _) = game_with_pending_decision();
    let second_land = in_hand(&mut state, ALICE, land());

    assert_illegal(play_land(&mut state, ALICE, second_land), CHOICE_PENDING);
    assert!(state.is_in_hand(ALICE, second_land));
}

#[test]
fn a_pending_decision_blocks_a_spell() {
    let (mut state, _) = game_with_pending_decision();
    let spell = in_hand(&mut state, ALICE, creature(1, 1));

    assert_illegal(
        cast_spell(&mut state, ALICE, spell, &[], vec![]),
        CHOICE_PENDING,
    );
    assert!(state.stack.is_empty());
}

#[test]
fn a_pending_decision_blocks_a_pass() {
    let (mut state, _) = game_with_pending_decision();
    let phase = state.phase;

    assert_illegal(pass_priority(&mut state, ALICE), CHOICE_PENDING);
    assert_eq!(state.phase, phase);
    assert_eq!(state.priority_player().id, ALICE);
}

#[test]
fn a_pending_decision_blocks_a_mana_ability() {
    let (mut state, _) = game_with_pending_decision();
    let source = on_battlefield(&mut state, ALICE, mountain());

    assert_illegal(
        activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY),
        CHOICE_PENDING,
    );
    assert!(!state.objects[&source].tapped);
}

#[test]
fn conceding_drops_the_choice_of_the_player_who_leaves() {
    let (mut state, _) = game_with_pending_decision();
    state.add_player(Player::new(CAROL, "Carol"));

    concede(&mut state, ALICE).unwrap();

    assert!(state.pending_decision.is_none());
    pass_priority(&mut state, BOB).unwrap();
}

#[test]
fn conceding_keeps_the_choice_of_another_player() {
    let (mut state, _) = game_with_pending_decision();
    state.add_player(Player::new(CAROL, "Carol"));

    concede(&mut state, BOB).unwrap();

    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, ALICE);
}
