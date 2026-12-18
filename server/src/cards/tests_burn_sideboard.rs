use super::tests_affinity_support::paid;
use super::tests_allosaurus_support::{choose_objects, offered};
use super::tests_burn_support::{
    cast_with_red, damage_marked, settle, BEARS, BOLT, BOLTWAVE, LAVA_SPIKE, MASTODON,
    SPELL_DAMAGE, STARTING_LIFE,
};
use super::tests_living_end_support::start_next_upkeep;
use super::tests_ponza_support::{alice_has_priority, bob_has_priority, bobs_turn};
use super::tests_support::{
    add_mana, cast, definition, game, graveyard, in_hand, life, object, permanent, player, resolve,
    ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::event::DamageTarget;
use crate::game::mana::ManaType;
use crate::game::state::GameState;
use crate::store::action::GameAction;

const PALM: &str = "Deflecting Palm";
const LIZARD: &str = "Magebane Lizard";
const BARRAGE: &str = "Lithomantic Barrage";
const VORTEX: &str = "Roiling Vortex";
const SMASH: &str = "Smash to Smithereens";
const BAUBLE: &str = "Mishra's Bauble";
const MIND_STONE: &str = "Mind Stone";
const COUNTERSPELL: &str = "Counterspell";
const ONE_RED: u32 = 1;
const ONE_WHITE: u32 = 1;
const SMASH_MANA: u32 = 2;
const BEARS_MANA: u32 = 2;
const BEARS_DAMAGE: u32 = 2;
const BARRAGE_DAMAGE: u32 = 1;
const FIRST_SPELL_DAMAGE: i32 = 1;
const SECOND_SPELL_DAMAGE: i32 = 2;
const VORTEX_UPKEEP_DAMAGE: i32 = 1;
const VORTEX_FREE_SPELL_DAMAGE: i32 = 5;
const VORTEX_ABILITY: usize = 0;
const LIFE_GAIN: u32 = 3;
const COUNTERSPELL_MANA: u32 = 2;
const FOUNDRY: &str = "Sacred Foundry";
const MOUNTAIN: &str = "Mountain";

const RED_ABILITY: usize = 0;
const FOUNDRY_WHITE_ABILITY: usize = 1;

fn tap_for_mana(state: &mut GameState, land: ObjectId, ability_index: usize) {
    GameAction::ActivateManaAbility {
        object_id: land,
        ability_index,
        chosen_permanent: None,
        paying_for: None,
    }
    .apply(state, ALICE)
    .unwrap();
}

fn offers_cast(state: &GameState, card: ObjectId) -> bool {
    for_player(state, ALICE).iter().any(
        |action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == card),
    )
}

fn cast_palm(state: &mut GameState) {
    let palm = in_hand(state, ALICE, PALM);
    add_mana(state, ALICE, ManaType::Red, ONE_RED);
    add_mana(state, ALICE, ManaType::White, ONE_WHITE);
    cast(state, ALICE, palm, vec![]).unwrap();
}

fn creature_hits_alice(state: &mut GameState, creature: ObjectId) {
    state.deal_damage(
        creature,
        DamageTarget::Player(ALICE.into()),
        BEARS_DAMAGE,
        true,
    );
}

// CR 615.1: the damage is prevented once, and the Palm deals it to the
// controller of the chosen source.
#[test]
fn deflecting_palm_turns_the_next_damage_of_the_chosen_source_on_its_controller() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    cast_palm(&mut state);
    resolve(&mut state);
    assert!(offered(&state).contains(&bears));
    choose_objects(&mut state, ALICE, &[bears]);

    creature_hits_alice(&mut state, bears);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - BEARS_DAMAGE as i32);

    creature_hits_alice(&mut state, bears);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - BEARS_DAMAGE as i32);
}

#[test]
fn deflecting_palm_ignores_damage_from_another_source() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    let mastodon = permanent(&mut state, BOB, MASTODON);
    cast_palm(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[bears]);

    creature_hits_alice(&mut state, mastodon);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - BEARS_DAMAGE as i32);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 609.7a: a spell on the stack can be the chosen source.
#[test]
fn deflecting_palm_turns_a_spell_on_the_stack_on_its_caster() {
    let mut state = game();
    let bolt = in_hand(&mut state, BOB, BOLT);
    bob_has_priority(&mut state);
    cast_with_red(&mut state, BOB, bolt, ONE_RED, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);
    cast_palm(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[bolt]);
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
}

#[test]
fn the_deflection_ends_with_the_turn() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    cast_palm(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[bears]);

    state.turn_trackers.reset_for_new_turn();
    creature_hits_alice(&mut state, bears);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - BEARS_DAMAGE as i32);
}

// CR 608.2h: the count is read as the ability resolves, so the second
// noncreature spell of the turn costs its caster 2 life.
#[test]
fn magebane_lizard_counts_the_noncreature_spells_their_caster_cast_this_turn() {
    let mut state = game();
    permanent(&mut state, BOB, LIZARD);
    let spike = in_hand(&mut state, ALICE, LAVA_SPIKE);
    let boltwave = in_hand(&mut state, ALICE, BOLTWAVE);

    cast_with_red(&mut state, ALICE, spike, ONE_RED, vec![player(BOB)]).unwrap();
    settle(&mut state);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - FIRST_SPELL_DAMAGE);

    cast_with_red(&mut state, ALICE, boltwave, ONE_RED, vec![]).unwrap();
    settle(&mut state);
    assert_eq!(
        life(&state, ALICE),
        STARTING_LIFE - FIRST_SPELL_DAMAGE - SECOND_SPELL_DAMAGE
    );
}

#[test]
fn magebane_lizard_ignores_a_creature_spell() {
    let mut state = game();
    permanent(&mut state, BOB, LIZARD);
    let bears = in_hand(&mut state, ALICE, BEARS);
    add_mana(&mut state, ALICE, ManaType::Green, BEARS_MANA);

    cast(&mut state, ALICE, bears, vec![]).unwrap();
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn lithomantic_barrage_deals_five_damage_to_a_white_creature_and_one_to_a_green_one() {
    let mut state = game();
    let mastodon = permanent(&mut state, BOB, MASTODON);
    let bears = permanent(&mut state, BOB, BEARS);
    let at_white = in_hand(&mut state, ALICE, BARRAGE);
    let at_green = in_hand(&mut state, ALICE, BARRAGE);

    cast_with_red(&mut state, ALICE, at_white, ONE_RED, vec![object(mastodon)]).unwrap();
    resolve(&mut state);
    cast_with_red(&mut state, ALICE, at_green, ONE_RED, vec![object(bears)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&mastodon));
    assert_eq!(damage_marked(&state, bears), BARRAGE_DAMAGE);
}

// CR 101.2: a spell that can't be countered resolves through Counterspell.
#[test]
fn lithomantic_barrage_resolves_through_a_counterspell() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    let barrage = in_hand(&mut state, ALICE, BARRAGE);
    let counterspell = in_hand(&mut state, BOB, COUNTERSPELL);
    assert!(definition(BARRAGE).casting.cant_be_countered);

    cast_with_red(&mut state, ALICE, barrage, ONE_RED, vec![object(bears)]).unwrap();
    bob_has_priority(&mut state);
    add_mana(&mut state, BOB, ManaType::Blue, COUNTERSPELL_MANA);
    cast(&mut state, BOB, counterspell, vec![object(barrage)]).unwrap();
    alice_has_priority(&mut state);
    settle(&mut state);

    assert!(graveyard(&state, BOB).contains(&counterspell));

    assert_eq!(damage_marked(&state, bears), BARRAGE_DAMAGE);
}

#[test]
fn roiling_vortex_deals_one_damage_to_the_player_whose_upkeep_begins() {
    let mut state = game();
    permanent(&mut state, ALICE, VORTEX);

    start_next_upkeep(&mut state);
    settle(&mut state);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - VORTEX_UPKEEP_DAMAGE);
    assert_eq!(life(&state, BOB), STARTING_LIFE);

    bobs_turn(&mut state);
    start_next_upkeep(&mut state);
    settle(&mut state);
    assert_eq!(life(&state, BOB), STARTING_LIFE - VORTEX_UPKEEP_DAMAGE);
}

// CR 601.2h: no mana was spent on a spell with mana cost {0}.
#[test]
fn roiling_vortex_deals_five_damage_to_the_caster_of_a_spell_no_mana_was_spent_on() {
    let mut state = game();
    permanent(&mut state, BOB, VORTEX);
    let bauble = in_hand(&mut state, ALICE, BAUBLE);
    let spike = in_hand(&mut state, ALICE, LAVA_SPIKE);

    cast(&mut state, ALICE, bauble, vec![]).unwrap();
    settle(&mut state);
    assert_eq!(
        life(&state, ALICE),
        STARTING_LIFE - VORTEX_FREE_SPELL_DAMAGE
    );

    cast_with_red(&mut state, ALICE, spike, ONE_RED, vec![player(BOB)]).unwrap();
    settle(&mut state);
    assert_eq!(
        life(&state, ALICE),
        STARTING_LIFE - VORTEX_FREE_SPELL_DAMAGE
    );
}

// CR 119.7: the opponents gain no life until the turn ends.
#[test]
fn roiling_vortex_stops_the_opponents_life_gain_for_the_turn() {
    let mut state = game();
    let vortex = permanent(&mut state, ALICE, VORTEX);
    add_mana(&mut state, ALICE, ManaType::Red, ONE_RED);

    activate_ability(
        &mut state,
        ALICE,
        vortex,
        VORTEX_ABILITY,
        vec![],
        &[paid(ManaType::Red, ONE_RED)],
    )
    .unwrap();
    resolve(&mut state);
    state.gain_life(BOB, LIFE_GAIN);
    state.gain_life(ALICE, LIFE_GAIN);

    assert_eq!(life(&state, BOB), STARTING_LIFE);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + LIFE_GAIN as i32);

    state.turn_trackers.reset_for_new_turn();
    state.gain_life(BOB, LIFE_GAIN);
    assert_eq!(life(&state, BOB), STARTING_LIFE + LIFE_GAIN as i32);
}

#[test]
fn smash_to_smithereens_destroys_an_artifact_and_deals_three_damage_to_its_controller() {
    let mut state = game();
    let stone = permanent(&mut state, BOB, MIND_STONE);
    let smash = in_hand(&mut state, ALICE, SMASH);

    cast_with_red(&mut state, ALICE, smash, SMASH_MANA, vec![object(stone)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&stone));
    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn smash_to_smithereens_cannot_target_a_creature_that_is_not_an_artifact() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    let smash = in_hand(&mut state, ALICE, SMASH);

    let refused = cast_with_red(&mut state, ALICE, smash, SMASH_MANA, vec![object(bears)]);

    assert!(refused.is_err());
}

// CR 305.6: Sacred Foundry is a Mountain Plains, so it taps for the white
// mana of the Palm.
#[test]
fn deflecting_palm_is_offered_and_paid_for_with_a_sacred_foundry_and_a_mountain() {
    let mut state = game();
    let palm = in_hand(&mut state, ALICE, PALM);
    let mountain = permanent(&mut state, ALICE, MOUNTAIN);
    let foundry = permanent(&mut state, ALICE, FOUNDRY);
    assert!(offers_cast(&state, palm));

    tap_for_mana(&mut state, mountain, RED_ABILITY);
    tap_for_mana(&mut state, foundry, FOUNDRY_WHITE_ABILITY);
    cast(&mut state, ALICE, palm, vec![]).unwrap();

    assert!(state.stack.contains(&palm));
}
