use super::{for_player, LegalAction};
use crate::engine::actions::combat::declare_attackers;
use crate::engine::actions::tests_support::{creature, on_battlefield, registered, ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::{AttackTarget, AttackerInfo, GameState};

/// "Creatures with power greater than the number of cards in your hand
/// can't attack."
const HAND_SIZE_LIMIT: &str = "Ensnaring Bridge";

/// Alice is the active player and has priority.
fn declare_attackers_step() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    state
}

fn listed_attackers(state: &GameState) -> Vec<ObjectId> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::DeclareAttackers { attackers, .. } => Some(attackers),
            _ => None,
        })
        .expect("Alice has no action to declare attackers")
}

// CR 508.1a, 302.6, 702.3b
#[test]
fn the_action_lists_the_creatures_that_can_attack() {
    let mut state = declare_attackers_step();
    let first = on_battlefield(&mut state, ALICE, creature(2, 2));
    let tapped = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.objects.get_mut(&tapped).unwrap().tapped = true;
    let new = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.objects.get_mut(&new).unwrap().summoning_sick = true;
    let wall = on_battlefield(&mut state, ALICE, creature(0, 4));
    let keywords = &mut state.objects.get_mut(&wall).unwrap().keywords;
    keywords.insert(Keyword::Defender, 1);
    let second = on_battlefield(&mut state, ALICE, creature(1, 1));
    on_battlefield(&mut state, BOB, creature(2, 2));

    assert_eq!(listed_attackers(&state), vec![first, second]);
}

// The greedy HTTP player chose attackers from the battlefield, which does
// not show that this effect stops a creature.
#[test]
fn a_creature_that_an_effect_stops_from_attacking_is_not_listed() {
    let mut state = declare_attackers_step();
    let small = on_battlefield(&mut state, ALICE, creature(0, 1));
    on_battlefield(&mut state, ALICE, creature(2, 2));
    on_battlefield(&mut state, BOB, registered(HAND_SIZE_LIMIT));

    assert_eq!(listed_attackers(&state), vec![small]);
}

#[test]
fn the_declaration_accepts_every_listed_attacker_together() {
    let mut state = declare_attackers_step();
    on_battlefield(&mut state, ALICE, creature(2, 2));
    on_battlefield(&mut state, ALICE, creature(1, 1));
    let attackers = listed_attackers(&state)
        .into_iter()
        .map(|object_id| AttackerInfo {
            object_id,
            target: AttackTarget::Player(BOB.into()),
        })
        .collect();

    declare_attackers(&mut state, ALICE, attackers).unwrap();
}
