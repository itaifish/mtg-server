use super::tests_affinity_support::paid;
use super::tests_burn_support::{
    cast_with_red, damage_marked, settle, BEARS, BOLTWAVE, LAVA_SPIKE, MASTODON, MOUNTAIN,
    SPELL_DAMAGE, STARTING_LIFE,
};
use super::tests_living_end_support::{resolve_top, start_next_upkeep, yes_or_no, YES};
use super::tests_support::{
    add_mana, answer, game, graveyard, in_hand, life, object, permanent, player, resolve, ALICE,
    BOB,
};
use crate::engine::actions::activate_ability;
use crate::game::effect::living_end::time_counter;
use crate::game::mana::ManaType;
use crate::game::state::DecisionAnswer;
use crate::game::zone::ZoneType;

const RIFT_BOLT: &str = "Rift Bolt";
const SKEWER: &str = "Skewer the Critics";
const BLAZE: &str = "Searing Blaze";
const SUSPEND: usize = 0;
const ONE_RED: u32 = 1;
const TWO_RED: u32 = 2;
const BLAZE_MANA: u32 = 2;
const BLAZE_DAMAGE: u32 = 1;
const BLAZE_LANDFALL_DAMAGE: u32 = 3;
const LIFE_LOST: u32 = 1;
/// The second way the engine offers, after the mana cost.
const SPECTACLE_WAY: u32 = 1;

#[test]
fn lava_spike_deals_three_damage_to_a_player_and_cannot_target_a_creature() {
    let mut state = game();
    let spike = in_hand(&mut state, ALICE, LAVA_SPIKE);
    let bears = permanent(&mut state, BOB, BEARS);

    let at_creature = cast_with_red(&mut state, ALICE, spike, ONE_RED, vec![object(bears)]);
    assert!(at_creature.is_err());

    cast_with_red(&mut state, ALICE, spike, 0, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
}

#[test]
fn boltwave_deals_three_damage_to_each_opponent_and_none_to_its_caster() {
    let mut state = game();
    let boltwave = in_hand(&mut state, ALICE, BOLTWAVE);

    cast_with_red(&mut state, ALICE, boltwave, ONE_RED, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

// CR 702.62a: suspending exiles the card with a time counter. The upkeep
// trigger removes it, and the card is then cast without paying its cost.
#[test]
fn rift_bolt_is_suspended_for_red_and_cast_at_the_next_upkeep() {
    let mut state = game();
    let rift_bolt = in_hand(&mut state, ALICE, RIFT_BOLT);
    add_mana(&mut state, ALICE, ManaType::Red, ONE_RED);

    activate_ability(
        &mut state,
        ALICE,
        rift_bolt,
        SUSPEND,
        vec![],
        &[paid(ManaType::Red, ONE_RED)],
    )
    .unwrap();
    assert!(state.exile.contains(&rift_bolt));
    assert!(state.stack.is_empty());
    assert_eq!(state.objects[&rift_bolt].counter_count(&time_counter()), 1);

    start_next_upkeep(&mut state);
    resolve_top(&mut state);
    assert_eq!(state.objects[&rift_bolt].counter_count(&time_counter()), 0);
    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![player(BOB)]),
        );
    }
    assert!(state.stack.contains(&rift_bolt));
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
    assert!(graveyard(&state, ALICE).contains(&rift_bolt));
}

#[test]
fn rift_bolt_is_cast_from_the_hand_for_three_mana() {
    let mut state = game();
    let rift_bolt = in_hand(&mut state, ALICE, RIFT_BOLT);
    let bears = permanent(&mut state, BOB, BEARS);

    let underpaid = cast_with_red(&mut state, ALICE, rift_bolt, TWO_RED, vec![object(bears)]);
    assert!(underpaid.is_err());

    cast_with_red(&mut state, ALICE, rift_bolt, ONE_RED, vec![object(bears)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&bears));
}

// CR 702.137a: spectacle {R} is open once an opponent has lost life this
// turn.
#[test]
fn skewer_the_critics_costs_one_red_after_an_opponent_lost_life() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);

    let before_life_loss = cast_with_red(&mut state, ALICE, skewer, ONE_RED, vec![player(BOB)]);
    assert!(before_life_loss.is_err());

    state.lose_life(BOB, LIFE_LOST);
    cast_with_red(&mut state, ALICE, skewer, 0, vec![player(BOB)]).unwrap();
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![SPECTACLE_WAY]),
    );
    resolve(&mut state);

    assert_eq!(
        life(&state, BOB),
        STARTING_LIFE - LIFE_LOST as i32 - SPELL_DAMAGE
    );
}

#[test]
fn skewer_the_critics_costs_three_when_only_its_caster_lost_life() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    state.lose_life(ALICE, LIFE_LOST);

    let cheap = cast_with_red(&mut state, ALICE, skewer, ONE_RED, vec![player(BOB)]);
    assert!(cheap.is_err());

    cast_with_red(&mut state, ALICE, skewer, TWO_RED, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
}

#[test]
fn searing_blaze_deals_one_damage_to_each_target_without_a_land_this_turn() {
    let mut state = game();
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    let mastodon = permanent(&mut state, BOB, MASTODON);
    permanent(&mut state, ALICE, MOUNTAIN);

    cast_with_red(
        &mut state,
        ALICE,
        blaze,
        BLAZE_MANA,
        vec![player(BOB), object(mastodon)],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - BLAZE_DAMAGE as i32);
    assert_eq!(damage_marked(&state, mastodon), BLAZE_DAMAGE);
}

// CR 207.2c: landfall counts a land that entered under the caster's control
// this turn, however it entered.
#[test]
fn searing_blaze_deals_three_damage_to_each_target_after_a_land_entered() {
    let mut state = game();
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    let mastodon = permanent(&mut state, BOB, MASTODON);
    let mountain = in_hand(&mut state, ALICE, MOUNTAIN);
    state.move_object(mountain, ZoneType::Battlefield);

    cast_with_red(
        &mut state,
        ALICE,
        blaze,
        BLAZE_MANA,
        vec![player(BOB), object(mastodon)],
    )
    .unwrap();
    settle(&mut state);

    assert_eq!(
        life(&state, BOB),
        STARTING_LIFE - BLAZE_LANDFALL_DAMAGE as i32
    );
    assert_eq!(damage_marked(&state, mastodon), BLAZE_LANDFALL_DAMAGE);
}

#[test]
fn a_land_that_entered_under_the_opponent_is_no_landfall_for_searing_blaze() {
    let mut state = game();
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    let mastodon = permanent(&mut state, BOB, MASTODON);
    let mountain = in_hand(&mut state, BOB, MOUNTAIN);
    state.move_object(mountain, ZoneType::Battlefield);

    cast_with_red(
        &mut state,
        ALICE,
        blaze,
        BLAZE_MANA,
        vec![player(BOB), object(mastodon)],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(damage_marked(&state, mastodon), BLAZE_DAMAGE);
}

#[test]
fn searing_blaze_cannot_target_the_casters_creature() {
    let mut state = game();
    let blaze = in_hand(&mut state, ALICE, BLAZE);
    let bears = permanent(&mut state, ALICE, BEARS);

    let refused = cast_with_red(
        &mut state,
        ALICE,
        blaze,
        BLAZE_MANA,
        vec![player(BOB), object(bears)],
    );

    assert!(refused.is_err());
}
