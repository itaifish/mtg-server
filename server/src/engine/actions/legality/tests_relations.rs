//! CR 115.1, 601.2c: a target that an earlier target restricts, such as
//! "target creature that player controls".

use super::super::targets::{check_targets_from, is_legal_target_from};
use super::{target_choices, RelatedTargets};
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{main_phase_game, ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::effect::extended::{ExtendedTargetKind, TargetController};
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::{add_creature, add_object};
use crate::game::state::{GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const PLANESWALKER: &str = "Liliana of the Veil";
const SIZE: i32 = 2;
const FIRST: usize = 0;
const ONE_TARGET: usize = 1;

fn three_player_game() -> GameState {
    let mut state = main_phase_game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    state
}

fn creature(state: &mut GameState, owner: &str) -> ObjectId {
    add_creature(state, owner, SIZE, SIZE)
}

fn planeswalker(state: &mut GameState, owner: &str) -> ObjectId {
    let id = add_object(state, owner, card_by_name(PLANESWALKER).unwrap().clone());
    state.battlefield.insert(id);
    id
}

fn player(id: &str) -> SpellTarget {
    SpellTarget::Player(id.to_string())
}

fn object(id: ObjectId) -> SpellTarget {
    SpellTarget::Object(id)
}

fn creature_of(player: TargetController) -> Vec<TargetKind> {
    vec![TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(TargetKind::Creature),
        player,
    })]
}

/// "Target player or planeswalker and target creature that player or that
/// planeswalker's controller controls."
fn player_and_their_creature() -> Vec<Vec<TargetKind>> {
    vec![
        vec![TargetKind::Player, TargetKind::Planeswalker],
        creature_of(TargetController::OfTarget(FIRST)),
    ]
}

fn check(state: &GameState, targets: &[SpellTarget]) -> bool {
    check_targets_from(state, ALICE, None, &player_and_their_creature(), targets).is_ok()
}

#[test]
fn a_related_target_must_be_controlled_by_the_player_chosen_among_three() {
    let mut state = three_player_game();
    let alices = creature(&mut state, ALICE);
    let bobs = creature(&mut state, BOB);
    let carols = creature(&mut state, CAROL);

    assert!(check(&state, &[player(BOB), object(bobs)]));
    assert!(check(&state, &[player(CAROL), object(carols)]));
    assert!(check(&state, &[player(ALICE), object(alices)]));
    assert!(!check(&state, &[player(BOB), object(carols)]));
    assert!(!check(&state, &[player(CAROL), object(alices)]));
}

#[test]
fn a_related_target_must_be_controlled_by_the_controller_of_the_planeswalker_chosen() {
    let mut state = three_player_game();
    let walker = planeswalker(&mut state, CAROL);
    let bobs = creature(&mut state, BOB);
    let carols = creature(&mut state, CAROL);

    assert!(check(&state, &[object(walker), object(carols)]));
    assert!(!check(&state, &[object(walker), object(bobs)]));
}

#[test]
fn each_choice_of_the_earlier_target_lists_the_related_targets() {
    let mut state = three_player_game();
    let walker = planeswalker(&mut state, CAROL);
    let bobs = creature(&mut state, BOB);
    let carols = creature(&mut state, CAROL);

    let choices = target_choices(&state, (ALICE, None), &player_and_their_creature(), None);

    // Alice controls no creature, so she is no choice for the first target.
    assert_eq!(
        choices[0].legal,
        vec![player(BOB), player(CAROL), object(walker)]
    );
    assert_eq!(choices[0].relation, None);
    assert_eq!(choices[1].legal, vec![object(bobs), object(carols)]);
    assert_eq!(
        choices[1].relation,
        Some(RelatedTargets {
            of_target: FIRST,
            choices: vec![
                (player(BOB), vec![object(bobs)]),
                (player(CAROL), vec![object(carols)]),
                (object(walker), vec![object(carols)]),
            ],
        })
    );
}

#[test]
fn every_listed_pair_passes_the_check_and_every_other_pair_fails() {
    let mut state = three_player_game();
    planeswalker(&mut state, BOB);
    creature(&mut state, ALICE);
    creature(&mut state, BOB);
    creature(&mut state, CAROL);
    let requirements = player_and_their_creature();

    let choices = target_choices(&state, (ALICE, None), &requirements, None);
    let relation = choices[1].relation.as_ref().unwrap();

    for (earlier, related) in &relation.choices {
        for later in &choices[1].legal {
            let pair = [earlier.clone(), later.clone()];
            assert_eq!(check(&state, &pair), related.contains(later), "{pair:?}");
        }
    }
}

// CR 601.2c: a spell that needs both targets can't be cast when no player
// controls a creature.
#[test]
fn no_choice_is_left_when_no_earlier_target_has_a_related_target() {
    let mut state = three_player_game();
    planeswalker(&mut state, BOB);

    let choices = target_choices(&state, (ALICE, None), &player_and_their_creature(), None);

    assert_eq!(choices[0].legal, vec![]);
    assert_eq!(choices[1].legal, vec![]);
}

// CR 601.2c: "up to" lets the later target be left out, so every earlier
// target stays a choice.
#[test]
fn an_optional_related_target_leaves_every_earlier_target_a_choice() {
    let mut state = three_player_game();
    let bobs = creature(&mut state, BOB);
    let requirements = player_and_their_creature();

    let choices = target_choices(&state, (ALICE, None), &requirements, Some(ONE_TARGET));

    assert_eq!(
        choices[0].legal,
        vec![player(ALICE), player(BOB), player(CAROL)]
    );
    assert_eq!(choices[1].legal, vec![object(bobs)]);
    assert!(check_targets_from(&state, ALICE, None, &requirements[..1], &[player(CAROL)]).is_ok());
}

// CR 603.2: the player of the triggering event.
#[test]
fn a_target_of_a_bound_player_is_a_permanent_that_player_controls() {
    let mut state = three_player_game();
    let bobs = creature(&mut state, BOB);
    let carols = creature(&mut state, CAROL);
    let kinds = creature_of(TargetController::Bound(BOB.to_string()));

    assert!(is_legal_target_from(
        &state,
        ALICE,
        None,
        &kinds,
        &object(bobs)
    ));
    assert!(!is_legal_target_from(
        &state,
        ALICE,
        None,
        &kinds,
        &object(carols)
    ));
    assert!(!is_legal_target_from(
        &state,
        ALICE,
        None,
        &kinds,
        &player(BOB)
    ));
}

#[test]
fn a_target_of_an_event_player_that_is_not_bound_has_no_legal_choice() {
    let mut state = three_player_game();
    let bobs = creature(&mut state, BOB);
    let kinds = creature_of(TargetController::EventPlayer);

    assert!(!is_legal_target_from(
        &state,
        ALICE,
        None,
        &kinds,
        &object(bobs)
    ));
}
