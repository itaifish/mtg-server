//! CR 115.1, 601.2c: a target that an earlier target restricts, such as
//! "target creature that player controls".

use super::super::targets::{check_targets_from, is_legal_target_from};
use super::{target_choices, RelatedTargets};
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{main_phase_game, ALICE, BOB};
use crate::game::card::{CardDefinition, CardType, ObjectId};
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
const SECOND: usize = 1;
const THIRD: usize = 2;
const TWO_TARGETS: usize = 2;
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

fn artifact(state: &mut GameState, owner: &str) -> ObjectId {
    let definition = CardDefinition {
        card_types: vec![CardType::Artifact],
        ..Default::default()
    };
    let id = add_object(state, owner, definition);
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
    vec![controlled_by(TargetKind::Creature, player)]
}

fn controlled_by(kind: TargetKind, player: TargetController) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(kind),
        player,
    })
}

/// Each choice of a player or permanent for every requirement that the
/// check of the cast accepts.
fn accepted(state: &GameState, requirements: &[Vec<TargetKind>]) -> Vec<Vec<SpellTarget>> {
    let players = state.living_turn_order.iter().map(|id| player(id));
    let permanents = state.battlefield.iter().copied().map(object);
    let everything: Vec<SpellTarget> = players.chain(permanents).collect();
    let mut choices: Vec<Vec<SpellTarget>> = vec![vec![]];
    for _ in requirements {
        choices = choices
            .iter()
            .flat_map(|chosen| {
                everything
                    .iter()
                    .map(|target| [chosen.as_slice(), std::slice::from_ref(target)].concat())
            })
            .collect();
    }
    choices.retain(|targets| check_targets_from(state, ALICE, None, requirements, targets).is_ok());
    choices
}

/// The choices list a target when an accepted choice of every target has
/// it, and list two related targets together when one has both.
fn assert_lists_what_the_check_accepts(state: &GameState, requirements: &[Vec<TargetKind>]) {
    let accepted = accepted(state, requirements);
    let choices = target_choices(state, (ALICE, None), requirements, None);
    for (index, listed) in choices.iter().enumerate() {
        for candidate in accepted.iter().map(|targets| &targets[index]) {
            assert!(listed.legal.contains(candidate), "{index}: {candidate:?}");
        }
        for target in &listed.legal {
            let is_accepted = accepted.iter().any(|targets| targets[index] == *target);
            assert!(is_accepted, "{index}: {target:?}");
        }
        let Some(relation) = &listed.relation else {
            continue;
        };
        let earlier_targets: Vec<&SpellTarget> = relation
            .choices
            .iter()
            .map(|(earlier, _)| earlier)
            .collect();
        let earlier_legal: Vec<&SpellTarget> = choices[relation.of_target].legal.iter().collect();
        assert_eq!(earlier_targets, earlier_legal);
        for (earlier, related) in &relation.choices {
            for later in &listed.legal {
                let together = accepted.iter().any(|targets| {
                    targets[relation.of_target] == *earlier && targets[index] == *later
                });
                assert_eq!(related.contains(later), together, "{earlier:?} {later:?}");
            }
        }
    }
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

// CR 601.2c: "target player, target planeswalker, and target creature that
// both that player and that planeswalker's controller control."
#[test]
fn a_target_that_two_earlier_targets_restrict_is_legal_with_both() {
    let mut state = three_player_game();
    let bobs_walker = planeswalker(&mut state, BOB);
    let carols_walker = planeswalker(&mut state, CAROL);
    creature(&mut state, ALICE);
    let bobs = [creature(&mut state, BOB), creature(&mut state, BOB)];
    let carols = creature(&mut state, CAROL);
    let of_both = controlled_by(
        controlled_by(TargetKind::Creature, TargetController::OfTarget(SECOND)),
        TargetController::OfTarget(FIRST),
    );
    let requirements = vec![
        vec![TargetKind::Player],
        vec![TargetKind::Planeswalker],
        vec![of_both],
    ];

    let choices = target_choices(&state, (ALICE, None), &requirements, None);

    assert_eq!(choices[FIRST].legal, vec![player(BOB), player(CAROL)]);
    assert_eq!(
        choices[SECOND].legal,
        vec![object(bobs_walker), object(carols_walker)]
    );
    assert_eq!(choices[SECOND].relation, None);
    assert_eq!(
        choices[THIRD].legal,
        vec![object(bobs[0]), object(bobs[1]), object(carols)]
    );
    assert_eq!(
        choices[THIRD].relation,
        Some(RelatedTargets {
            of_target: FIRST,
            choices: vec![
                (player(BOB), vec![object(bobs[0]), object(bobs[1])]),
                (player(CAROL), vec![object(carols)]),
            ],
        })
    );
    assert_lists_what_the_check_accepts(&state, &requirements);
}

#[test]
fn a_target_with_kinds_that_name_different_targets_is_legal_as_either() {
    let mut state = three_player_game();
    let bobs = creature(&mut state, BOB);
    let carols = artifact(&mut state, CAROL);
    let requirements = vec![
        vec![TargetKind::Player],
        vec![TargetKind::Player],
        vec![
            controlled_by(TargetKind::Creature, TargetController::OfTarget(FIRST)),
            controlled_by(TargetKind::Artifact, TargetController::OfTarget(SECOND)),
        ],
    ];

    let choices = target_choices(&state, (ALICE, None), &requirements, None);

    assert_eq!(
        choices[THIRD].relation,
        Some(RelatedTargets {
            of_target: FIRST,
            choices: vec![
                (player(ALICE), vec![object(carols)]),
                (player(BOB), vec![object(bobs), object(carols)]),
                (player(CAROL), vec![object(carols)]),
            ],
        })
    );
    assert_lists_what_the_check_accepts(&state, &requirements);
}

// CR 601.2c: "target player, target planeswalker that player controls, and
// target creature that planeswalker's controller controls."
#[test]
fn a_relation_to_a_related_target_leaves_only_choices_that_fit_all_three() {
    let mut state = three_player_game();
    planeswalker(&mut state, BOB);
    let carols_walker = planeswalker(&mut state, CAROL);
    let carols = creature(&mut state, CAROL);
    let requirements = vec![
        vec![TargetKind::Player],
        vec![controlled_by(
            TargetKind::Planeswalker,
            TargetController::OfTarget(FIRST),
        )],
        creature_of(TargetController::OfTarget(SECOND)),
    ];

    let choices = target_choices(&state, (ALICE, None), &requirements, None);

    assert_eq!(choices[FIRST].legal, vec![player(CAROL)]);
    assert_eq!(choices[SECOND].legal, vec![object(carols_walker)]);
    assert_eq!(choices[THIRD].legal, vec![object(carols)]);
    assert_lists_what_the_check_accepts(&state, &requirements);
}

#[test]
fn a_target_that_names_a_later_target_is_listed_with_the_later_one() {
    let mut state = three_player_game();
    let bobs = creature(&mut state, BOB);
    let carols = creature(&mut state, CAROL);
    let requirements = vec![
        creature_of(TargetController::OfTarget(SECOND)),
        vec![TargetKind::Player],
    ];

    let choices = target_choices(&state, (ALICE, None), &requirements, None);

    assert_eq!(choices[FIRST].legal, vec![object(bobs), object(carols)]);
    assert_eq!(choices[FIRST].relation, None);
    assert_eq!(choices[SECOND].legal, vec![player(BOB), player(CAROL)]);
    assert_eq!(
        choices[SECOND].relation,
        Some(RelatedTargets {
            of_target: FIRST,
            choices: vec![
                (object(bobs), vec![player(BOB)]),
                (object(carols), vec![player(CAROL)]),
            ],
        })
    );
    assert_lists_what_the_check_accepts(&state, &requirements);
}

// CR 601.2c: with "up to", the last target can be left out, so the two
// before it need only fit each other.
#[test]
fn an_optional_last_target_does_not_limit_the_related_targets_before_it() {
    let mut state = three_player_game();
    let bobs_walker = planeswalker(&mut state, BOB);
    let carols_walker = planeswalker(&mut state, CAROL);
    let carols = creature(&mut state, CAROL);
    let requirements = vec![
        vec![TargetKind::Player],
        vec![controlled_by(
            TargetKind::Planeswalker,
            TargetController::OfTarget(FIRST),
        )],
        creature_of(TargetController::OfTarget(SECOND)),
    ];

    let choices = target_choices(&state, (ALICE, None), &requirements, Some(TWO_TARGETS));

    assert_eq!(choices[FIRST].legal, vec![player(BOB), player(CAROL)]);
    assert_eq!(
        choices[SECOND].legal,
        vec![object(bobs_walker), object(carols_walker)]
    );
    assert_eq!(choices[THIRD].legal, vec![object(carols)]);
    assert_eq!(
        choices[THIRD].relation,
        Some(RelatedTargets {
            of_target: SECOND,
            choices: vec![
                (object(bobs_walker), vec![]),
                (object(carols_walker), vec![object(carols)]),
            ],
        })
    );
}
