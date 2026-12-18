use super::tests_burn_support::{
    cast_with_red, damage_marked, settle, LAVA_SPIKE, MASTODON, SPELL_DAMAGE, STARTING_LIFE,
};
use super::tests_support::{
    answer, game, in_hand, life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::{choose_trigger_targets, ActionError};
use crate::game::card::ObjectId;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const INCINERATOR: &str = "Chandra's Incinerator";
const BLAZE: &str = "Searing Blaze";
const LILIANA: &str = "Liliana of the Veil";
const LILIANA_LOYALTY: u32 = 3;
const ONE_RED: u32 = 1;
const BLAZE_MANA: u32 = 2;
const BLAZE_DAMAGE: u32 = 1;

fn three_player_game() -> GameState {
    let mut state = game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    state
}

/// Alice controls the Incinerator, and her Lava Spike deals damage to Bob.
fn spike_hits_bob(state: &mut GameState) {
    permanent(state, ALICE, INCINERATOR);
    let spike = in_hand(state, ALICE, LAVA_SPIKE);
    cast_with_red(state, ALICE, spike, ONE_RED, vec![player(BOB)]).unwrap();
    resolve(state);
}

fn cast_blaze(
    state: &mut GameState,
    first: SpellTarget,
    creature: ObjectId,
) -> Result<(), ActionError> {
    let blaze = in_hand(state, ALICE, BLAZE);
    let targets = vec![first, object(creature)];
    cast_with_red(state, ALICE, blaze, BLAZE_MANA, targets)
}

// CR 603.3d: "that player" is Bob, who was dealt the damage, so the one
// legal target is the creature he controls.
#[test]
fn chandras_incinerator_targets_the_creature_of_the_damaged_player_among_three() {
    let mut state = three_player_game();
    let bobs = permanent(&mut state, BOB, MASTODON);
    let carols = permanent(&mut state, CAROL, MASTODON);

    spike_hits_bob(&mut state);
    assert!(state.pending_decision.is_none());
    settle(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
    assert_eq!(damage_marked(&state, bobs), SPELL_DAMAGE as u32);
    assert_eq!(damage_marked(&state, carols), 0);
}

// CR 603.3d, 601.2c
#[test]
fn chandras_incinerator_refuses_a_creature_of_an_opponent_who_was_not_dealt_damage() {
    let mut state = three_player_game();
    let bobs = permanent(&mut state, BOB, MASTODON);
    let other = permanent(&mut state, BOB, MASTODON);
    let carols = permanent(&mut state, CAROL, MASTODON);

    spike_hits_bob(&mut state);
    let Some(DecisionKind::ChooseObjects { legal, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone())
    else {
        panic!("the trigger asks for its target");
    };
    assert_eq!(legal, vec![object(bobs), object(other)]);
    let refused = choose_trigger_targets(&mut state, ALICE, vec![object(carols)]);
    assert!(refused.is_err());

    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(other)]),
    );
    settle(&mut state);

    assert_eq!(damage_marked(&state, other), SPELL_DAMAGE as u32);
    assert_eq!(damage_marked(&state, carols), 0);
}

// CR 603.3d: an ability with no legal target is removed.
#[test]
fn chandras_incinerator_has_no_target_when_only_another_opponent_has_a_creature() {
    let mut state = three_player_game();
    let carols = permanent(&mut state, CAROL, MASTODON);

    spike_hits_bob(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(state.stack.is_empty());
    assert_eq!(damage_marked(&state, carols), 0);
}

// CR 601.2c, 115.1: the creature must be one "that player" controls, so
// the cast with Carol's creature is illegal.
#[test]
fn searing_blaze_refuses_a_creature_the_targeted_player_does_not_control() {
    let mut state = three_player_game();
    permanent(&mut state, BOB, MASTODON);
    let carols = permanent(&mut state, CAROL, MASTODON);

    let refused = cast_blaze(&mut state, player(BOB), carols);

    assert!(refused.is_err());
    assert!(state.stack.is_empty());
}

#[test]
fn searing_blaze_deals_damage_to_a_creature_of_the_targeted_player_among_three() {
    let mut state = three_player_game();
    let bobs = permanent(&mut state, BOB, MASTODON);
    permanent(&mut state, CAROL, MASTODON);

    cast_blaze(&mut state, player(BOB), bobs).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - BLAZE_DAMAGE as i32);
    assert_eq!(damage_marked(&state, bobs), BLAZE_DAMAGE);
}

// CR 115.1: with a planeswalker as the first target, the creature must be
// one that the planeswalker's controller controls.
#[test]
fn searing_blaze_reads_the_controller_of_a_targeted_planeswalker() {
    let mut state = three_player_game();
    let liliana = permanent(&mut state, BOB, LILIANA);
    state.objects.get_mut(&liliana).unwrap().loyalty_counters = LILIANA_LOYALTY;
    let bobs = permanent(&mut state, BOB, MASTODON);
    let carols = permanent(&mut state, CAROL, MASTODON);

    let refused = cast_blaze(&mut state, object(liliana), carols);
    assert!(refused.is_err());
    cast_blaze(&mut state, object(liliana), bobs).unwrap();
    resolve(&mut state);

    let loyalty = state.objects[&liliana].loyalty_counters;
    assert_eq!(loyalty, LILIANA_LOYALTY - BLAZE_DAMAGE);
    assert_eq!(damage_marked(&state, carols), 0);
    assert_eq!(damage_marked(&state, bobs), BLAZE_DAMAGE);
}
