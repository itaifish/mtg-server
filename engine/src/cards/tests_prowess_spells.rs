use super::tests_affinity_support::{choose, is_on_battlefield};
use super::tests_control_support::{choose_objects, legal_objects, library};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, power_toughness, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, cast_spell_with, pass_priority, play_land};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const STARTING_LIFE: i32 = 20;
const FLASHBACK: CastWay = CastWay::Alternative(0);
const NO_GIFT_MODE: u32 = 0;
const GIFT_MODE: u32 = 1;
const TARN_FETCH: usize = 0;
const ISLAND: &str = "Island";
const FIND_NOTHING: &str = "Find nothing";
const DELIRIUM_CARDS: [&str; 4] = ["Lightning Bolt", "Preordain", "Mishra's Bauble", "Mountain"];
const NOT_IN_HAND: &str = "card is not in your hand";

fn turn_on_delirium(state: &mut GameState) {
    for name in DELIRIUM_CARDS {
        in_graveyard(state, ALICE, name);
    }
}

fn flashback(dart: ObjectId, mountain: ObjectId) -> CastRequest {
    CastRequest {
        object_id: dart,
        targets: Some(vec![player(BOB)]),
        way: Some(FLASHBACK),
        sacrificed: Some(vec![mountain]),
        ..Default::default()
    }
}

fn flood_maw(spell: ObjectId, mode: u32, target: ObjectId) -> CastRequest {
    CastRequest {
        object_id: spell,
        targets: Some(vec![object(target)]),
        modes: Some(vec![mode]),
        ..Default::default()
    }
}

#[test]
fn lava_dart_deals_one_damage() {
    let mut state = game();
    let dart = in_hand(&mut state, ALICE, "Lava Dart");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, dart, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
    assert_eq!(graveyard(&state, ALICE), vec![dart]);
}

// CR 702.34a: the flashback cost is a sacrificed Mountain, and the card is
// exiled as it leaves the stack.
#[test]
fn lava_dart_flashes_back_by_sacrificing_a_mountain_and_is_exiled() {
    let mut state = game();
    let dart = in_graveyard(&mut state, ALICE, "Lava Dart");
    let mountain = permanent(&mut state, ALICE, "Mountain");

    cast_spell_with(&mut state, ALICE, flashback(dart, mountain)).unwrap();
    assert_eq!(graveyard(&state, ALICE), vec![mountain]);
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
    assert!(state.exile.contains(&dart));
}

// CR 305.6: a Steam Vents is a Mountain.
#[test]
fn lava_dart_flashes_back_by_sacrificing_a_nonbasic_mountain() {
    let mut state = game();
    let dart = in_graveyard(&mut state, ALICE, "Lava Dart");
    let vents = permanent(&mut state, ALICE, "Steam Vents");

    cast_spell_with(&mut state, ALICE, flashback(dart, vents)).unwrap();

    assert!(graveyard(&state, ALICE).contains(&vents));
}

#[test]
fn lava_dart_has_no_flashback_without_a_mountain() {
    let mut state = game();
    let dart = in_graveyard(&mut state, ALICE, "Lava Dart");
    let island = permanent(&mut state, ALICE, "Island");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert!(cast_spell_with(&mut state, ALICE, flashback(dart, island)).is_err());
    assert_illegal(
        cast(&mut state, ALICE, dart, vec![player(BOB)]),
        NOT_IN_HAND,
    );
    let listed = for_player(&state, ALICE).iter().any(
        |action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == dart),
    );
    assert!(!listed);
}

// CR 702.34a: "any time it would leave the stack" covers a counter.
#[test]
fn a_countered_flashback_lava_dart_is_exiled() {
    let mut state = game();
    let dart = in_graveyard(&mut state, ALICE, "Lava Dart");
    let mountain = permanent(&mut state, ALICE, "Mountain");
    let pierce = in_hand(&mut state, BOB, "Spell Pierce");
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast_spell_with(&mut state, ALICE, flashback(dart, mountain)).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, pierce, vec![object(dart)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&dart));
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 107.4f: with no green mana, the Phyrexian symbol costs 2 life.
#[test]
fn mutagenic_growth_gives_plus_two_plus_two_for_two_life() {
    let mut state = game();
    let growth = in_hand(&mut state, ALICE, "Mutagenic Growth");
    let piker = permanent(&mut state, ALICE, "Goblin Piker");

    cast(&mut state, ALICE, growth, vec![object(piker)]).unwrap();
    resolve(&mut state);

    assert_eq!(power_toughness(&state, piker), (4, 3));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 2);
}

#[test]
fn mutagenic_growth_is_paid_with_green_mana_when_the_pool_has_it() {
    let mut state = game();
    let growth = in_hand(&mut state, ALICE, "Mutagenic Growth");
    let piker = permanent(&mut state, ALICE, "Goblin Piker");
    add_mana(&mut state, ALICE, ManaType::Green, 1);

    cast(&mut state, ALICE, growth, vec![object(piker)]).unwrap();
    resolve(&mut state);

    assert_eq!(power_toughness(&state, piker), (4, 3));
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn violent_urge_gives_plus_one_power_and_first_strike() {
    let mut state = game();
    let urge = in_hand(&mut state, ALICE, "Violent Urge");
    let piker = permanent(&mut state, ALICE, "Goblin Piker");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, urge, vec![object(piker)]).unwrap();
    resolve(&mut state);

    assert_eq!(power_toughness(&state, piker), (3, 1));
    assert!(state.has_effective_keyword(piker, &Keyword::FirstStrike));
    assert!(!state.has_effective_keyword(piker, &Keyword::DoubleStrike));
}

#[test]
fn violent_urge_with_delirium_gives_double_strike() {
    let mut state = game();
    let urge = in_hand(&mut state, ALICE, "Violent Urge");
    let piker = permanent(&mut state, ALICE, "Goblin Piker");
    turn_on_delirium(&mut state);
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, urge, vec![object(piker)]).unwrap();
    resolve(&mut state);

    assert_eq!(power_toughness(&state, piker), (3, 1));
    assert!(state.has_effective_keyword(piker, &Keyword::DoubleStrike));
}

#[test]
fn unholy_heat_deals_two_damage_without_delirium() {
    let mut state = game();
    let heat = in_hand(&mut state, ALICE, "Unholy Heat");
    let courser = permanent(&mut state, BOB, "Centaur Courser");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, heat, vec![object(courser)]).unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, courser));
    assert_eq!(state.objects[&courser].damage_marked, 2);
}

#[test]
fn unholy_heat_deals_six_damage_with_delirium() {
    let mut state = game();
    let heat = in_hand(&mut state, ALICE, "Unholy Heat");
    let courser = permanent(&mut state, BOB, "Centaur Courser");
    turn_on_delirium(&mut state);
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, heat, vec![object(courser)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&courser));
}

#[test]
fn unholy_heat_cannot_target_a_player() {
    let mut state = game();
    let heat = in_hand(&mut state, ALICE, "Unholy Heat");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert!(cast(&mut state, ALICE, heat, vec![player(BOB)]).is_err());
}

/// Alice casts Expressive Iteration with Mountain, Lightning Bolt and
/// Preordain on top of her library, Preordain on top.
fn iterate(state: &mut GameState) -> [ObjectId; 3] {
    let iteration = in_hand(state, ALICE, "Expressive Iteration");
    in_library(state, ALICE, &["Island", "Island"]);
    let looked = in_library(state, ALICE, &["Mountain", "Lightning Bolt", "Preordain"]);
    add_mana(state, ALICE, ManaType::Blue, 1);
    add_mana(state, ALICE, ManaType::Red, 1);
    cast(state, ALICE, iteration, vec![]).unwrap();
    resolve(state);
    [looked[0], looked[1], looked[2]]
}

#[test]
fn expressive_iteration_puts_one_card_in_hand_one_on_the_bottom_and_exiles_one() {
    let mut state = game();
    let [mountain, bolt, preordain] = iterate(&mut state);

    assert_eq!(legal_objects(&state), vec![preordain, bolt, mountain]);
    choose_objects(&mut state, ALICE, &[preordain]);
    assert_eq!(legal_objects(&state), vec![bolt, mountain]);
    choose_objects(&mut state, ALICE, &[mountain]);

    assert_eq!(hand(&state, ALICE), vec![preordain]);
    assert!(state.exile.contains(&mountain));
    assert_eq!(library(&state, ALICE).first(), Some(&bolt));
    assert!(state.pending_decision.is_none());
}

// CR 305.1: "play" covers playing the exiled card as a land.
#[test]
fn expressive_iteration_lets_its_controller_play_the_exiled_land_this_turn() {
    let mut state = game();
    let [mountain, _, preordain] = iterate(&mut state);
    choose_objects(&mut state, ALICE, &[preordain]);
    choose_objects(&mut state, ALICE, &[mountain]);

    let listed = for_player(&state, ALICE).iter().any(
        |action| matches!(action, LegalAction::PlayLand { object_id } if *object_id == mountain),
    );
    play_land(&mut state, ALICE, mountain).unwrap();

    assert!(listed);
    assert!(is_on_battlefield(&state, mountain));
}

#[test]
fn expressive_iteration_lets_its_controller_cast_the_exiled_spell_this_turn() {
    let mut state = game();
    let [mountain, bolt, _] = iterate(&mut state);
    choose_objects(&mut state, ALICE, &[mountain]);
    choose_objects(&mut state, ALICE, &[bolt]);
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 3);
    assert!(graveyard(&state, ALICE).contains(&bolt));
}

#[test]
fn the_opponent_cannot_play_the_card_expressive_iteration_exiled() {
    let mut state = game();
    let [mountain, bolt, _] = iterate(&mut state);
    choose_objects(&mut state, ALICE, &[mountain]);
    choose_objects(&mut state, ALICE, &[bolt]);

    assert!(state.may_play_from_exile(ALICE, bolt));
    assert!(!state.may_play_from_exile(BOB, bolt));
    assert!(!state.may_cast_from_exile(BOB, bolt));
}

// With two cards in the library, one goes to the hand and the other to
// the bottom, in the printed order.
#[test]
fn expressive_iteration_with_two_cards_exiles_none() {
    let mut state = game();
    let iteration = in_hand(&mut state, ALICE, "Expressive Iteration");
    let looked = in_library(&mut state, ALICE, &["Mountain", "Lightning Bolt"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, iteration, vec![]).unwrap();
    resolve(&mut state);

    choose_objects(&mut state, ALICE, &[looked[1]]);

    assert_eq!(hand(&state, ALICE), vec![looked[1]]);
    assert_eq!(library(&state, ALICE), vec![looked[0]]);
    assert!(state.pending_decision.is_none());
}

#[test]
fn spell_pierce_counters_a_noncreature_spell_whose_controller_cannot_pay() {
    let mut state = game();
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    let pierce = in_hand(&mut state, BOB, "Spell Pierce");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, pierce, vec![object(bolt)]).unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![bolt]);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

#[test]
fn spell_pierce_does_not_counter_a_spell_whose_controller_pays_two() {
    let mut state = game();
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    let pierce = in_hand(&mut state, BOB, "Spell Pierce");
    for _ in 0..2 {
        permanent(&mut state, ALICE, "Mountain");
    }
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, pierce, vec![object(bolt)]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    settle(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 3);
}

#[test]
fn spell_pierce_cannot_target_a_creature_spell() {
    let mut state = game();
    let piker = in_hand(&mut state, ALICE, "Goblin Piker");
    let pierce = in_hand(&mut state, BOB, "Spell Pierce");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast(&mut state, ALICE, piker, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    assert!(cast(&mut state, BOB, pierce, vec![object(piker)]).is_err());
}

#[test]
fn into_the_flood_maw_returns_a_creature_an_opponent_controls() {
    let mut state = game();
    let maw = in_hand(&mut state, ALICE, "Into the Flood Maw");
    let courser = permanent(&mut state, BOB, "Centaur Courser");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    cast_spell_with(&mut state, ALICE, flood_maw(maw, NO_GIFT_MODE, courser)).unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, BOB), vec![courser]);
    assert!(tokens_named(&state, "Fish").is_empty());
}

#[test]
fn into_the_flood_maw_without_the_gift_cannot_target_an_artifact() {
    let mut state = game();
    let maw = in_hand(&mut state, ALICE, "Into the Flood Maw");
    let bauble = permanent(&mut state, BOB, "Mishra's Bauble");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    assert!(cast_spell_with(&mut state, ALICE, flood_maw(maw, NO_GIFT_MODE, bauble)).is_err());
}

#[test]
fn into_the_flood_maw_cannot_target_a_permanent_its_caster_controls() {
    let mut state = game();
    let maw = in_hand(&mut state, ALICE, "Into the Flood Maw");
    let piker = permanent(&mut state, ALICE, "Goblin Piker");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    assert!(cast_spell_with(&mut state, ALICE, flood_maw(maw, GIFT_MODE, piker)).is_err());
}

// CR 702.174b: the opponent creates the Fish before the permanent returns.
#[test]
fn into_the_flood_maw_with_the_gift_returns_a_nonland_permanent_and_gives_a_tapped_fish() {
    let mut state = game();
    let maw = in_hand(&mut state, ALICE, "Into the Flood Maw");
    let bauble = permanent(&mut state, BOB, "Mishra's Bauble");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    cast_spell_with(&mut state, ALICE, flood_maw(maw, GIFT_MODE, bauble)).unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, BOB), vec![bauble]);
    let fish = tokens_named(&state, "Fish");
    assert_eq!(fish.len(), 1);
    assert_eq!(state.objects[&fish[0]].controller(), BOB);
    assert!(state.objects[&fish[0]].tapped);
    assert_eq!(power_toughness(&state, fish[0]), (1, 1));
}

#[test]
fn into_the_flood_maw_with_the_gift_cannot_target_a_land() {
    let mut state = game();
    let maw = in_hand(&mut state, ALICE, "Into the Flood Maw");
    let island = permanent(&mut state, BOB, "Island");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    assert!(cast_spell_with(&mut state, ALICE, flood_maw(maw, GIFT_MODE, island)).is_err());
}

#[test]
fn scalding_tarn_fetches_an_island_or_a_mountain() {
    let mut state = game();
    let tarn = permanent(&mut state, ALICE, "Scalding Tarn");
    in_library(&mut state, ALICE, &["Swamp", "Plains"]);
    let island = in_library(&mut state, ALICE, &[ISLAND])[0];

    activate_ability(&mut state, ALICE, tarn, TARN_FETCH, vec![], &[]).unwrap();
    resolve(&mut state);
    let DecisionKind::ChooseMode { options, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected a choice of the card to find");
    };
    assert_eq!(options, &vec![ISLAND.to_string(), FIND_NOTHING.to_string()]);
    choose(&mut state, ALICE, ISLAND);
    settle(&mut state);

    assert!(is_on_battlefield(&state, island));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
    assert!(graveyard(&state, ALICE).contains(&tarn));
}
