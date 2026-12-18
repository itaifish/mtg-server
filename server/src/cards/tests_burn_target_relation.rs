//! CR 115.1, 601.2c: Searing Blaze's second target is a creature that the
//! first target's player controls, checked as the spell is cast.

use super::tests_burn_support::{cast_with_red, damage_marked, MASTODON, STARTING_LIFE};
use super::tests_support::{game, in_hand, life, object, permanent, player, resolve, ALICE, BOB};
use crate::engine::legal_actions::{for_player, LegalAction, RelatedTargets, TargetRequirement};
use crate::game::card::ObjectId;
use crate::game::state::{GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const BLAZE: &str = "Searing Blaze";
const LILIANA: &str = "Liliana of the Veil";
const BLAZE_MANA: u32 = 2;
const BLAZE_DAMAGE: u32 = 1;
const FIRST_TARGET: usize = 0;

fn three_player_game() -> GameState {
    let mut state = game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    state
}

/// The targets of Alice's cast action for the card, or `None` when the
/// engine does not list the card.
fn listed_targets(state: &GameState, card: ObjectId) -> Option<Vec<TargetRequirement>> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                ..
            } if object_id == card => Some(target_requirements),
            _ => None,
        })
}

#[test]
fn searing_blaze_lists_for_each_first_target_the_creatures_its_player_controls() {
    let mut state = three_player_game();
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    let liliana = permanent(&mut state, CAROL, LILIANA);
    let bobs = permanent(&mut state, BOB, MASTODON);
    let carols = permanent(&mut state, CAROL, MASTODON);

    let requirements = listed_targets(&state, blaze).unwrap();

    // Alice controls no creature, so she is not a first target.
    assert_eq!(
        requirements[0].legal_targets,
        vec![player(BOB), player(CAROL), object(liliana)]
    );
    assert_eq!(requirements[0].relation, None);
    assert_eq!(
        requirements[1].legal_targets,
        vec![object(bobs), object(carols)]
    );
    assert_eq!(
        requirements[1].relation,
        Some(RelatedTargets {
            of_target: FIRST_TARGET,
            choices: vec![
                (player(BOB), vec![object(bobs)]),
                (player(CAROL), vec![object(carols)]),
                (object(liliana), vec![object(carols)]),
            ],
        })
    );
}

#[test]
fn searing_blaze_accepts_each_listed_pair_and_no_other_among_three() {
    let mut state = three_player_game();
    permanent(&mut state, CAROL, LILIANA);
    permanent(&mut state, ALICE, MASTODON);
    permanent(&mut state, BOB, MASTODON);
    permanent(&mut state, CAROL, MASTODON);
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    let requirements = listed_targets(&state, blaze).unwrap();
    let relation = requirements[1].relation.clone().unwrap();

    for (first, related) in &relation.choices {
        for creature in &requirements[1].legal_targets {
            let mut trial = state.clone();
            let targets = vec![first.clone(), creature.clone()];
            let cast = cast_with_red(&mut trial, ALICE, blaze, BLAZE_MANA, targets);
            assert_eq!(cast.is_ok(), related.contains(creature), "{first:?}");
        }
    }
}

// The printed card says "target player", so its caster is a legal target.
#[test]
fn searing_blaze_can_target_its_caster_and_a_creature_they_control() {
    let mut state = game();
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    let mine = permanent(&mut state, ALICE, MASTODON);

    let requirements = listed_targets(&state, blaze).unwrap();
    assert_eq!(requirements[0].legal_targets, vec![player(ALICE)]);
    assert_eq!(requirements[1].legal_targets, vec![object(mine)]);

    let targets = vec![player(ALICE), object(mine)];
    cast_with_red(&mut state, ALICE, blaze, BLAZE_MANA, targets).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - BLAZE_DAMAGE as i32);
    assert_eq!(damage_marked(&state, mine), BLAZE_DAMAGE);
}

#[test]
fn searing_blaze_refuses_an_opponent_and_a_creature_of_its_caster() {
    let mut state = game();
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    let mine = permanent(&mut state, ALICE, MASTODON);
    permanent(&mut state, BOB, MASTODON);

    let targets = vec![player(BOB), object(mine)];
    let refused = cast_with_red(&mut state, ALICE, blaze, BLAZE_MANA, targets);

    assert!(refused.is_err());
}

// CR 601.2c: the spell needs both targets.
#[test]
fn searing_blaze_is_not_listed_when_no_player_controls_a_creature() {
    let mut state = three_player_game();
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    permanent(&mut state, BOB, LILIANA);

    assert_eq!(listed_targets(&state, blaze), None);
}
