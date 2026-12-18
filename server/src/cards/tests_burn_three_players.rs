use super::tests_burn_support::{
    cast_with_red, damage_marked, settle, LAVA_SPIKE, MASTODON, SPELL_DAMAGE, STARTING_LIFE,
};
use super::tests_support::{
    answer, game, in_hand, life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::state::{DecisionAnswer, GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const INCINERATOR: &str = "Chandra's Incinerator";
const BLAZE: &str = "Searing Blaze";
const LILIANA: &str = "Liliana of the Veil";
const LILIANA_LOYALTY: u32 = 3;
const ONE_RED: u32 = 1;
const BLAZE_MANA: u32 = 2;
const BLAZE_DAMAGE: u32 = 1;
const BLAZES_CAST: u32 = 2;

fn three_player_game() -> GameState {
    let mut state = game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    state
}

fn spike_hits_bob_and_incinerator_targets(state: &mut GameState, target: ObjectId) {
    permanent(state, ALICE, INCINERATOR);
    let spike = in_hand(state, ALICE, LAVA_SPIKE);
    cast_with_red(state, ALICE, spike, ONE_RED, vec![player(BOB)]).unwrap();
    resolve(state);
    assert!(state.pending_decision.is_some());
    answer(state, ALICE, DecisionAnswer::Objects(vec![object(target)]));
    settle(state);
}

fn cast_blaze(state: &mut GameState, first: ObjectId, creature: ObjectId) {
    let blaze = in_hand(state, ALICE, BLAZE);
    let targets = vec![object(first), object(creature)];
    cast_with_red(state, ALICE, blaze, BLAZE_MANA, targets).unwrap();
    resolve(state);
}

// CR 608.2b: "that player" is Bob, who was dealt the damage, so a creature
// that Carol controls is an illegal target as the ability resolves.
#[test]
fn chandras_incinerator_deals_no_damage_to_a_creature_of_an_opponent_who_was_not_dealt_damage() {
    let mut state = three_player_game();
    permanent(&mut state, BOB, MASTODON);
    let carols = permanent(&mut state, CAROL, MASTODON);

    spike_hits_bob_and_incinerator_targets(&mut state, carols);

    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
    assert_eq!(damage_marked(&state, carols), 0);
}

#[test]
fn chandras_incinerator_deals_that_much_damage_to_a_creature_of_the_damaged_player_among_three() {
    let mut state = three_player_game();
    let bobs = permanent(&mut state, BOB, MASTODON);
    let carols = permanent(&mut state, CAROL, MASTODON);

    spike_hits_bob_and_incinerator_targets(&mut state, bobs);

    assert_eq!(damage_marked(&state, bobs), SPELL_DAMAGE as u32);
    assert_eq!(damage_marked(&state, carols), 0);
}

// CR 608.2b: the creature must be one "that player" controls. Carol's is an
// illegal target as the spell resolves, and Bob is still dealt damage.
#[test]
fn searing_blaze_deals_no_damage_to_a_creature_the_targeted_player_does_not_control() {
    let mut state = three_player_game();
    let carols = permanent(&mut state, CAROL, MASTODON);
    let blaze = in_hand(&mut state, ALICE, BLAZE);

    let targets = vec![player(BOB), object(carols)];
    cast_with_red(&mut state, ALICE, blaze, BLAZE_MANA, targets).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - BLAZE_DAMAGE as i32);
    assert_eq!(damage_marked(&state, carols), 0);
}

#[test]
fn searing_blaze_deals_damage_to_a_creature_of_the_targeted_player_among_three() {
    let mut state = three_player_game();
    let bobs = permanent(&mut state, BOB, MASTODON);
    let blaze = in_hand(&mut state, ALICE, BLAZE);

    let targets = vec![player(BOB), object(bobs)];
    cast_with_red(&mut state, ALICE, blaze, BLAZE_MANA, targets).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - BLAZE_DAMAGE as i32);
    assert_eq!(damage_marked(&state, bobs), BLAZE_DAMAGE);
}

// CR 608.2b: with a planeswalker as the first target, the creature must be
// one that the planeswalker's controller controls.
#[test]
fn searing_blaze_reads_the_controller_of_a_targeted_planeswalker() {
    let mut state = three_player_game();
    let liliana = permanent(&mut state, BOB, LILIANA);
    state.objects.get_mut(&liliana).unwrap().loyalty_counters = LILIANA_LOYALTY;
    let bobs = permanent(&mut state, BOB, MASTODON);
    let carols = permanent(&mut state, CAROL, MASTODON);

    cast_blaze(&mut state, liliana, carols);
    cast_blaze(&mut state, liliana, bobs);

    let loyalty = state.objects[&liliana].loyalty_counters;
    assert_eq!(loyalty, LILIANA_LOYALTY - BLAZES_CAST * BLAZE_DAMAGE);
    assert_eq!(damage_marked(&state, carols), 0);
    assert_eq!(damage_marked(&state, bobs), BLAZE_DAMAGE);
}
