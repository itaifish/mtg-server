use super::tests_affinity_support::is_on_battlefield;
use super::tests_control_support::{choose_objects, legal_objects};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    attack_bob, game, graveyard, hand, in_hand, in_library, life, permanent, resolve, ALICE, BOB,
};
use super::tests_toolbox_support::block;
use crate::engine::actions::combat::declare_blockers;
use crate::engine::actions::tests_support::pass_all;
use crate::engine::actions::{activate_ability, check_state_and_triggers};
use crate::game::card::{ObjectId, Supertype};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{GameState, RING_NAME};

const BOROMIR: &str = "Boromir, Warden of the Tower";
const WOLF: &str = "Young Wolf";
const LIONS: &str = "Savannah Lions";
const GIANT: &str = "Hill Giant";
const GOOSE: &str = "Gilded Goose";
const SACRIFICE: usize = 0;
const STARTING_LIFE: i32 = 20;
const WOLF_POWER: i32 = 1;
const RING_DRAIN: i32 = 3;

fn ring_emblems(state: &GameState) -> usize {
    state
        .command
        .iter()
        .filter(|id| state.objects[*id].definition.name == RING_NAME)
        .count()
}

/// The Ring has tempted Alice `times` times, and `bearer` is her
/// Ring-bearer.
fn tempted(state: &mut GameState, times: u32, bearer: ObjectId) {
    for _ in 0..times {
        state.tempt_with_ring(&ALICE.to_string());
    }
    state.set_ring_bearer(&ALICE.to_string(), bearer);
}

fn is_legendary(state: &GameState, object_id: ObjectId) -> bool {
    state
        .effective_card(object_id)
        .unwrap()
        .supertypes
        .contains(&Supertype::Legendary)
}

/// Both players pass, and Bob declares no blockers, until the end of
/// combat step. Every decision gets its first answer.
fn go_to_end_of_combat(state: &mut GameState) {
    while state.phase != Phase::Combat(CombatStep::EndOfCombat) {
        let waits_for_blockers = state.phase == Phase::Combat(CombatStep::DeclareBlockers)
            && state
                .combat
                .as_ref()
                .is_some_and(|combat| !combat.blockers_declared);
        if waits_for_blockers {
            declare_blockers(state, BOB, vec![]).unwrap();
        } else {
            pass_all(state).unwrap();
        }
        settle(state);
    }
}

// CR 701.54a, 701.54c
#[test]
fn boromir_gives_indestructible_and_the_ring_tempts_his_controller() {
    let mut state = game();
    let boromir = permanent(&mut state, ALICE, BOROMIR);
    let wolf = permanent(&mut state, ALICE, WOLF);
    let lions = permanent(&mut state, ALICE, LIONS);
    let theirs = permanent(&mut state, BOB, WOLF);

    activate_ability(&mut state, ALICE, boromir, SACRIFICE, vec![], &[]).unwrap();
    resolve(&mut state);
    assert_eq!(legal_objects(&state), vec![wolf, lions]);
    choose_objects(&mut state, ALICE, &[wolf]);

    assert!(state.has_effective_keyword(wolf, &Keyword::Indestructible));
    assert!(state.has_effective_keyword(lions, &Keyword::Indestructible));
    assert!(!state.has_effective_keyword(theirs, &Keyword::Indestructible));
    assert_eq!(ring_emblems(&state), 1);
    assert!(is_legendary(&state, wolf) && !is_legendary(&state, lions));
    assert_eq!(graveyard(&state, ALICE), vec![boromir]);
}

// CR 701.54a: with one creature there is nothing to choose.
#[test]
fn the_ring_takes_the_only_creature_as_the_ring_bearer() {
    let mut state = game();
    let boromir = permanent(&mut state, ALICE, BOROMIR);
    let wolf = permanent(&mut state, ALICE, WOLF);

    activate_ability(&mut state, ALICE, boromir, SACRIFICE, vec![], &[]).unwrap();
    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(is_legendary(&state, wolf));
}

// CR 701.54c: the player gets one emblem, however often the Ring tempts.
#[test]
fn the_ring_tempts_a_player_with_no_creature_and_gives_one_emblem() {
    let mut state = game();
    let first = permanent(&mut state, ALICE, BOROMIR);
    activate_ability(&mut state, ALICE, first, SACRIFICE, vec![], &[]).unwrap();
    resolve(&mut state);
    let second = permanent(&mut state, ALICE, BOROMIR);
    activate_ability(&mut state, ALICE, second, SACRIFICE, vec![], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(ring_emblems(&state), 1);
    assert_eq!(state.toolbox.rings[ALICE].tempted, 2);
    assert_eq!(state.toolbox.rings[ALICE].bearer, None);
}

// CR 701.54c: "can't be blocked by creatures with greater power".
#[test]
fn a_ring_bearer_cant_be_blocked_by_a_creature_with_greater_power() {
    let mut state = game();
    let wolf = permanent(&mut state, ALICE, WOLF);
    let giant = permanent(&mut state, BOB, GIANT);
    let small = permanent(&mut state, BOB, WOLF);
    tempted(&mut state, 1, wolf);
    attack_bob(&mut state, &[wolf]);

    assert!(block(&mut state, BOB, giant, wolf).is_err());
    block(&mut state, BOB, small, wolf).unwrap();
}

// CR 701.54a: the designation ends when the creature leaves.
#[test]
fn a_creature_that_leaves_the_battlefield_is_no_longer_the_ring_bearer() {
    let mut state = game();
    let wolf = permanent(&mut state, ALICE, WOLF);
    tempted(&mut state, 1, wolf);

    state.sacrifice(ALICE, wolf);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert!(is_on_battlefield(&state, wolf));
    assert!(!is_legendary(&state, wolf));
    assert_eq!(state.toolbox.rings[ALICE].bearer, None);
}

// CR 701.54c: the second temptation.
#[test]
fn a_ring_bearer_that_attacks_loots_after_two_temptations() {
    let mut state = game();
    let wolf = permanent(&mut state, ALICE, WOLF);
    let held = in_hand(&mut state, ALICE, "Forest");
    let top = in_library(&mut state, ALICE, &["Plains"])[0];
    tempted(&mut state, 2, wolf);

    attack_bob(&mut state, &[wolf]);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[held]);

    assert_eq!(hand(&state, ALICE), vec![top]);
    assert_eq!(graveyard(&state, ALICE), vec![held]);
}

#[test]
fn a_ring_bearer_that_attacks_does_not_loot_after_one_temptation() {
    let mut state = game();
    let wolf = permanent(&mut state, ALICE, WOLF);
    in_library(&mut state, ALICE, &["Plains"]);
    tempted(&mut state, 1, wolf);

    attack_bob(&mut state, &[wolf]);

    assert!(state.stack.is_empty());
    assert!(hand(&state, ALICE).is_empty());
}

// CR 701.54c: the third temptation.
#[test]
fn a_creature_that_blocks_the_ring_bearer_is_sacrificed_at_end_of_combat() {
    let mut state = game();
    let lions = permanent(&mut state, ALICE, LIONS);
    let blocker = permanent(&mut state, BOB, GOOSE);
    in_library(&mut state, ALICE, &["Plains", "Plains"]);
    tempted(&mut state, 3, lions);

    attack_bob(&mut state, &[lions]);
    settle(&mut state);
    block(&mut state, BOB, blocker, lions).unwrap();
    settle(&mut state);
    assert!(is_on_battlefield(&state, blocker));
    go_to_end_of_combat(&mut state);
    settle(&mut state);

    assert_eq!(graveyard(&state, BOB), vec![blocker]);
}

// CR 701.54c: the fourth temptation.
#[test]
fn a_ring_bearer_that_deals_combat_damage_to_a_player_drains_three() {
    let mut state = game();
    let wolf = permanent(&mut state, ALICE, WOLF);
    in_library(&mut state, ALICE, &["Plains", "Plains"]);
    tempted(&mut state, 4, wolf);

    attack_bob(&mut state, &[wolf]);
    settle(&mut state);
    go_to_end_of_combat(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - WOLF_POWER - RING_DRAIN);
}
