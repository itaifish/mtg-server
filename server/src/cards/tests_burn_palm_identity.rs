use serde_json::json;

use super::tests_burn_support::{
    cast_with_red, creature_hits, palm_names, settle, BEARS, BEARS_DAMAGE, BOLT, PALM,
    SPELL_DAMAGE, STARTING_LIFE,
};
use super::tests_ponza_support::{alice_has_priority, bob_has_priority, bobs_turn};
use super::tests_support::{
    add_mana, cast, game, in_graveyard, in_hand, life, permanent, player, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::state::{Deflection, GameState};
use crate::game::zone::ZoneType;

const SEAL: &str = "Seal of Fire";
const SEAL_ABILITY: usize = 0;
const SEAL_DAMAGE: i32 = 2;
const BEARS_MANA: u32 = 2;
const ONE_RED: u32 = 1;

fn leaves_and_returns(state: &mut GameState, permanent: ObjectId) {
    state.move_object(permanent, ZoneType::Exile);
    state.move_object(permanent, ZoneType::Battlefield);
}

fn bob_sacrifices_seal_at_alice(state: &mut GameState, seal: ObjectId) {
    bob_has_priority(state);
    activate_ability(state, BOB, seal, SEAL_ABILITY, vec![player(ALICE)], &[]).unwrap();
    settle(state);
}

// CR 400.7: the creature that returns from exile is a new object, so the
// shield on the chosen creature does not apply to its damage.
#[test]
fn deflecting_palm_ignores_the_chosen_creature_after_it_left_and_returned() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    palm_names(&mut state, ALICE, bears);

    leaves_and_returns(&mut state, bears);
    creature_hits(&mut state, bears, ALICE);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - BEARS_DAMAGE as i32);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 400.7c, 609.7a: the shield on a permanent spell applies to the damage
// of the permanent that spell becomes.
#[test]
fn deflecting_palm_follows_a_creature_spell_to_the_creature_it_becomes() {
    let mut state = game();
    let bears = in_hand(&mut state, BOB, BEARS);
    bobs_turn(&mut state);
    add_mana(&mut state, BOB, ManaType::Green, BEARS_MANA);
    cast(&mut state, BOB, bears, vec![]).unwrap();
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bears);
    settle(&mut state);
    assert!(state.battlefield.contains(&bears));

    creature_hits(&mut state, bears, ALICE);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - BEARS_DAMAGE as i32);
}

// CR 400.7: the creature that spell became is a new object once it leaves
// the battlefield and returns.
#[test]
fn deflecting_palm_ignores_the_creature_a_chosen_spell_became_after_it_left_and_returned() {
    let mut state = game();
    let bears = in_hand(&mut state, BOB, BEARS);
    bobs_turn(&mut state);
    add_mana(&mut state, BOB, ManaType::Green, BEARS_MANA);
    cast(&mut state, BOB, bears, vec![]).unwrap();
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bears);
    settle(&mut state);

    leaves_and_returns(&mut state, bears);
    creature_hits(&mut state, bears, ALICE);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - BEARS_DAMAGE as i32);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 400.7: a card that is cast again is a new spell.
#[test]
fn deflecting_palm_ignores_a_chosen_spell_that_is_cast_again() {
    let mut state = game();
    let bolt = in_hand(&mut state, BOB, BOLT);
    bob_has_priority(&mut state);
    cast_with_red(&mut state, BOB, bolt, ONE_RED, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bolt);

    state.move_object(bolt, ZoneType::Hand);
    bob_has_priority(&mut state);
    cast_with_red(&mut state, BOB, bolt, ONE_RED, vec![player(ALICE)]).unwrap();
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - SPELL_DAMAGE);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 113.7a: the sacrificed Seal deals the damage as it last existed, and
// that is the permanent the player chose.
#[test]
fn deflecting_palm_prevents_the_damage_of_a_chosen_permanent_sacrificed_for_its_ability() {
    let mut state = game();
    let seal = permanent(&mut state, BOB, SEAL);
    palm_names(&mut state, ALICE, seal);

    bob_sacrifices_seal_at_alice(&mut state, seal);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - SEAL_DAMAGE);
}

// CR 400.7c, 113.7a: the Seal that the chosen spell became deals the damage
// as it last existed.
#[test]
fn deflecting_palm_prevents_the_damage_of_the_permanent_a_chosen_spell_became_and_sacrificed() {
    let mut state = game();
    let seal = in_hand(&mut state, BOB, SEAL);
    bobs_turn(&mut state);
    cast_with_red(&mut state, BOB, seal, ONE_RED, vec![]).unwrap();
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, seal);
    settle(&mut state);
    assert!(state.battlefield.contains(&seal));

    bob_sacrifices_seal_at_alice(&mut state, seal);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - SEAL_DAMAGE);
}

// CR 400.7: the Seal that returned is a new object, and it is the one that
// is sacrificed.
#[test]
fn deflecting_palm_ignores_an_ability_of_the_permanent_that_left_and_returned() {
    let mut state = game();
    let seal = permanent(&mut state, BOB, SEAL);
    palm_names(&mut state, ALICE, seal);

    leaves_and_returns(&mut state, seal);
    bob_sacrifices_seal_at_alice(&mut state, seal);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - SEAL_DAMAGE);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 615.8: the shield is used up by the damage it prevents, not by damage
// of a new object that it ignores.
#[test]
fn a_shield_that_ignored_a_new_object_is_not_used_up() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    palm_names(&mut state, ALICE, bears);

    leaves_and_returns(&mut state, bears);
    creature_hits(&mut state, bears, ALICE);

    assert_eq!(state.turn_trackers.deflections.len(), 1);
}

#[test]
fn a_shield_saved_without_the_stay_of_its_source_compares_the_id_alone() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    let palm = in_graveyard(&mut state, ALICE, PALM);
    let saved = json!({ "player": ALICE, "source": bears, "deflector": palm });
    let shield: Deflection = serde_json::from_value(saved).unwrap();
    state.turn_trackers.deflections.push(shield);

    leaves_and_returns(&mut state, bears);
    creature_hits(&mut state, bears, ALICE);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - BEARS_DAMAGE as i32);
}

// CR 400.7, 113.7a: an activated ability keeps the source it had as it
// went on the stack, also when a cost moved that source and it returned.
#[test]
fn deflecting_palm_prevents_the_damage_of_an_ability_of_the_chosen_permanent_after_it_returned() {
    let mut state = game();
    let seal = permanent(&mut state, BOB, SEAL);
    palm_names(&mut state, ALICE, seal);
    bob_has_priority(&mut state);
    activate_ability(
        &mut state,
        BOB,
        seal,
        SEAL_ABILITY,
        vec![player(ALICE)],
        &[],
    )
    .unwrap();
    let source_stay = state.stack.entries()[0].source_stay;
    let chosen = state.turn_trackers.deflections[0].chosen;
    assert_eq!(source_stay, chosen);

    leaves_and_returns(&mut state, seal);
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - SEAL_DAMAGE);
}

// CR 400.7: the permanent of a second cast is a new object. The shield on
// the first permanent spell does not follow the card to it.
#[test]
fn deflecting_palm_ignores_the_permanent_a_chosen_spell_becomes_when_it_is_cast_again() {
    let mut state = game();
    let bears = in_hand(&mut state, BOB, BEARS);
    bobs_turn(&mut state);
    add_mana(&mut state, BOB, ManaType::Green, BEARS_MANA);
    cast(&mut state, BOB, bears, vec![]).unwrap();
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bears);
    settle(&mut state);
    assert!(state.battlefield.contains(&bears));

    state.move_object(bears, ZoneType::Graveyard);
    state.move_object(bears, ZoneType::Hand);
    bob_has_priority(&mut state);
    add_mana(&mut state, BOB, ManaType::Green, BEARS_MANA);
    cast(&mut state, BOB, bears, vec![]).unwrap();
    settle(&mut state);
    assert!(state.battlefield.contains(&bears));
    creature_hits(&mut state, bears, ALICE);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - BEARS_DAMAGE as i32);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
    assert_eq!(state.turn_trackers.deflections.len(), 1);
}

// CR 400.7: a permanent that left, returned and left again is not the
// permanent the chosen spell became.
#[test]
fn deflecting_palm_ignores_the_ability_of_the_permanent_that_left_again() {
    let mut state = game();
    let seal = in_hand(&mut state, BOB, SEAL);
    bobs_turn(&mut state);
    cast_with_red(&mut state, BOB, seal, ONE_RED, vec![]).unwrap();
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, seal);
    settle(&mut state);
    assert!(state.battlefield.contains(&seal));

    leaves_and_returns(&mut state, seal);
    bob_sacrifices_seal_at_alice(&mut state, seal);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - SEAL_DAMAGE);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
    assert_eq!(state.turn_trackers.deflections.len(), 1);
}

// CR 400.7c, 601.2a: a shield saved on a permanent spell still follows the
// permanent when the cast start is the only link between them.
#[test]
fn a_saved_shield_on_a_spell_follows_the_permanent_of_the_same_cast() {
    let mut state = game();
    let bears = in_hand(&mut state, BOB, BEARS);
    bobs_turn(&mut state);
    add_mana(&mut state, BOB, ManaType::Green, BEARS_MANA);
    cast(&mut state, BOB, bears, vec![]).unwrap();
    let started_at = state.cast_record(bears).unwrap().started_at;
    let palm = in_graveyard(&mut state, ALICE, PALM);
    settle(&mut state);
    assert!(state.battlefield.contains(&bears));
    state.turn_trackers.deflections.push(Deflection {
        player: ALICE.into(),
        source: bears,
        deflector: palm,
        chosen: Some(crate::game::state::ZoneStay {
            zone: ZoneType::Stack,
            entered_at: started_at,
        }),
    });

    creature_hits(&mut state, bears, ALICE);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - BEARS_DAMAGE as i32);
}
