use super::card_by_name;
use super::tests_affinity_support::{choose, option_index};
use super::tests_ponza_support::{is_on_battlefield, is_tapped, library, no, yes, zone_of};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, in_library, life, object, permanent,
    resolve, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const WILDFIRE: &str = "Cleansing Wildfire";
const PRICE: &str = "Price of Freedom";
const PATH: &str = "Path to Exile";
const AVENGERS: &str = "Avengers Disassembled";
const MADCAP: &str = "Madcap Experiment";
const WRATH: &str = "Wrath of God";
const EMPERION: &str = "Platinum Emperion";
const AVENGERS_DAMAGE_MODE: &str = "Avengers Disassembled deals 3 damage to each creature.";
const AVENGERS_LAND_MODE: &str = "Destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle.";
const STARTING_LIFE: i32 = 20;

fn red_mana(state: &mut GameState, amount: u32) {
    add_mana(state, ALICE, ManaType::Red, amount);
}

fn cast_avengers(state: &mut GameState, labels: &[&str], targets: Vec<ObjectId>) -> ObjectId {
    let avengers = in_hand(state, ALICE, AVENGERS);
    red_mana(state, 3);
    cast(state, ALICE, avengers, vec![]).unwrap();
    let modes = labels
        .iter()
        .map(|label| option_index(state, label))
        .collect();
    answer(state, ALICE, DecisionAnswer::Modes(modes));
    for target in targets {
        answer(state, ALICE, DecisionAnswer::Objects(vec![object(target)]));
    }
    avengers
}

#[test]
fn cleansing_wildfire_destroys_a_land_its_controller_fetches_a_tapped_basic_and_you_draw() {
    let mut state = game();
    let wildfire = in_hand(&mut state, ALICE, WILDFIRE);
    let tower = permanent(&mut state, BOB, "Urza's Tower");
    let mountain = in_library(&mut state, BOB, &["Mountain"])[0];
    let drawn = in_library(&mut state, ALICE, &["Plains"])[0];
    red_mana(&mut state, 2);

    cast(&mut state, ALICE, wildfire, vec![object(tower)]).unwrap();
    resolve(&mut state);
    assert_eq!(graveyard(&state, BOB), [tower]);
    yes(&mut state, BOB);
    choose(&mut state, BOB, "Mountain");

    assert!(is_on_battlefield(&state, mountain));
    assert!(is_tapped(&state, mountain));
    assert_eq!(hand(&state, ALICE), [drawn]);
    assert_eq!(graveyard(&state, ALICE), [wildfire]);
}

#[test]
fn cleansing_wildfire_on_your_land_fetches_a_basic_for_you() {
    let mut state = game();
    let wildfire = in_hand(&mut state, ALICE, WILDFIRE);
    let foundry = permanent(&mut state, ALICE, "Sacred Foundry");
    let cards = in_library(&mut state, ALICE, &["Plains", "Mountain"]);
    red_mana(&mut state, 2);

    cast(&mut state, ALICE, wildfire, vec![object(foundry)]).unwrap();
    resolve(&mut state);
    yes(&mut state, ALICE);
    choose(&mut state, ALICE, "Plains");

    assert!(graveyard(&state, ALICE).contains(&foundry));
    assert!(is_on_battlefield(&state, cards[0]));
    assert_eq!(hand(&state, ALICE), [cards[1]]);
}

#[test]
fn price_of_freedom_destroys_an_artifact_or_a_land_of_an_opponent() {
    for name in ["Urza's Tower", "Chalice of the Void"] {
        let mut state = game();
        let price = in_hand(&mut state, ALICE, PRICE);
        let target = permanent(&mut state, BOB, name);
        let mountain = in_library(&mut state, BOB, &["Mountain"])[0];
        let drawn = in_library(&mut state, ALICE, &["Plains"])[0];
        red_mana(&mut state, 2);

        cast(&mut state, ALICE, price, vec![object(target)]).unwrap();
        resolve(&mut state);
        no(&mut state, BOB);

        assert_eq!(graveyard(&state, BOB), [target], "{name}");
        assert_eq!(library(&state, BOB), [mountain], "{name}");
        assert_eq!(hand(&state, ALICE), [drawn], "{name}");
    }
}

#[test]
fn price_of_freedom_cannot_target_your_permanent_or_a_creature() {
    let mut state = game();
    let price = in_hand(&mut state, ALICE, PRICE);
    let mine = permanent(&mut state, ALICE, "Sacred Foundry");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    red_mana(&mut state, 2);

    for target in [mine, bears] {
        assert!(cast(&mut state, ALICE, price, vec![object(target)]).is_err());
    }
    assert_eq!(hand(&state, ALICE), [price]);
}

#[test]
fn price_of_freedom_is_a_lesson() {
    let price = card_by_name(PRICE).unwrap();

    assert_eq!(price.subtypes, ["Lesson"]);
}

#[test]
fn path_to_exile_exiles_a_creature_and_its_controller_fetches_a_tapped_basic() {
    let mut state = game();
    let path = in_hand(&mut state, ALICE, PATH);
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let cards = in_library(&mut state, BOB, &["Stomping Ground", "Forest"]);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, path, vec![object(bears)]).unwrap();
    resolve(&mut state);
    assert_eq!(zone_of(&state, bears), Some(ZoneType::Exile));
    yes(&mut state, BOB);
    choose(&mut state, BOB, "Forest");

    assert!(is_on_battlefield(&state, cards[1]));
    assert!(is_tapped(&state, cards[1]));
    assert_eq!(library(&state, BOB), [cards[0]]);
}

#[test]
fn path_to_exile_cannot_target_a_land() {
    let mut state = game();
    let path = in_hand(&mut state, ALICE, PATH);
    let tower = permanent(&mut state, BOB, "Urza's Tower");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    assert!(cast(&mut state, ALICE, path, vec![object(tower)]).is_err());
}

#[test]
fn avengers_disassembled_deals_three_damage_to_each_creature() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let lions = permanent(&mut state, ALICE, "Savannah Lions");
    let emperion = permanent(&mut state, ALICE, EMPERION);

    cast_avengers(&mut state, &[AVENGERS_DAMAGE_MODE], vec![]);
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [bears]);
    assert!(graveyard(&state, ALICE).contains(&lions));
    assert!(is_on_battlefield(&state, emperion));
    assert_eq!(state.objects[&emperion].damage_marked, 3);
}

#[test]
fn avengers_disassembled_destroys_a_land_with_its_second_mode() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let tower = permanent(&mut state, BOB, "Urza's Tower");
    let mountain = in_library(&mut state, BOB, &["Mountain"])[0];

    cast_avengers(&mut state, &[AVENGERS_LAND_MODE], vec![tower]);
    resolve(&mut state);
    yes(&mut state, BOB);
    choose(&mut state, BOB, "Mountain");

    assert_eq!(graveyard(&state, BOB), [tower]);
    assert!(is_on_battlefield(&state, bears));
    assert!(is_tapped(&state, mountain));
}

#[test]
fn avengers_disassembled_does_both_when_both_modes_are_chosen() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let tower = permanent(&mut state, BOB, "Urza's Tower");

    cast_avengers(
        &mut state,
        &[AVENGERS_DAMAGE_MODE, AVENGERS_LAND_MODE],
        vec![tower],
    );
    resolve(&mut state);

    let dead = graveyard(&state, BOB);
    assert!(dead.contains(&bears));
    assert!(dead.contains(&tower));
}

#[test]
fn madcap_experiment_puts_the_first_artifact_onto_the_battlefield_and_deals_damage_for_each_card() {
    let mut state = game();
    let madcap = in_hand(&mut state, ALICE, MADCAP);
    let cards = in_library(
        &mut state,
        ALICE,
        &[
            "Mountain",
            "Chalice of the Void",
            "Plains",
            "Lightning Bolt",
        ],
    );
    red_mana(&mut state, 4);

    cast(&mut state, ALICE, madcap, vec![]).unwrap();
    resolve(&mut state);

    let chalice = cards[1];
    assert!(is_on_battlefield(&state, chalice));
    assert_eq!(state.objects[&chalice].controller(), ALICE);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 3);
    let library = library(&state, ALICE);
    assert_eq!(library.len(), 3);
    assert_eq!(
        library[2], cards[0],
        "the card under the artifact stays on top"
    );
    let mut bottom = library[..2].to_vec();
    bottom.sort_unstable();
    assert_eq!(bottom, [cards[2], cards[3]]);
    assert_eq!(graveyard(&state, ALICE), [madcap]);
}

#[test]
fn madcap_experiment_deals_no_damage_once_it_finds_platinum_emperion() {
    let mut state = game();
    let madcap = in_hand(&mut state, ALICE, MADCAP);
    let cards = in_library(&mut state, ALICE, &[EMPERION, "Plains", "Mountain"]);
    red_mana(&mut state, 4);

    cast(&mut state, ALICE, madcap, vec![]).unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, cards[0]));
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn madcap_experiment_with_no_artifact_reveals_the_library_and_deals_that_much_damage() {
    let mut state = game();
    let madcap = in_hand(&mut state, ALICE, MADCAP);
    let cards = in_library(&mut state, ALICE, &["Plains", "Mountain", "Lightning Bolt"]);
    red_mana(&mut state, 4);

    cast(&mut state, ALICE, madcap, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - 3);
    let mut library = library(&state, ALICE);
    library.sort_unstable();
    assert_eq!(library, cards);
}

#[test]
fn wrath_of_god_destroys_every_creature_and_leaves_an_indestructible_one() {
    let mut state = game();
    let wrath = in_hand(&mut state, ALICE, WRATH);
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let emperion = permanent(&mut state, ALICE, EMPERION);
    let ketramose = permanent(&mut state, BOB, "Ketramose, the New Dawn");
    let tower = permanent(&mut state, BOB, "Urza's Tower");
    add_mana(&mut state, ALICE, ManaType::White, 4);

    cast(&mut state, ALICE, wrath, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [bears]);
    assert_eq!(graveyard(&state, ALICE), [emperion, wrath]);
    assert!(is_on_battlefield(&state, ketramose));
    assert!(is_on_battlefield(&state, tower));
}

// CR 701.19c
#[test]
fn wrath_of_god_destroys_a_creature_with_a_regeneration_shield() {
    let mut state = game();
    let wrath = in_hand(&mut state, ALICE, WRATH);
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    state.add_regeneration_shield(bears);
    add_mana(&mut state, ALICE, ManaType::White, 4);

    cast(&mut state, ALICE, wrath, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [bears]);
}

#[test]
fn a_regeneration_shield_still_replaces_another_destruction() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    state.add_regeneration_shield(bears);

    assert!(!state.destroy(bears));
    assert!(is_on_battlefield(&state, bears));
    assert!(state.destroy_without_regeneration(bears));
}
