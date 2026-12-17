use super::tests_affinity_support::{choose, is_on_battlefield, paid, plus_one_counters};
use super::tests_rakdos_support::{answer_first, settle};
use super::tests_support::{
    add_mana, attack_bob, cast, game, graveyard, hand, in_graveyard, in_hand, life, object,
    permanent, power_toughness, resolve, ALICE, BOB,
};
use super::tests_toolbox_support::{block, food, foods, pool};
use crate::engine::actions::{activate_ability, activate_mana_ability, check_state_and_triggers};
use crate::game::mana::ManaType;
use crate::game::zone::ZoneType;

const FEEDER: &str = "Carrion Feeder";
const FAMILIAR: &str = "Cauldron Familiar";
const GOOSE: &str = "Gilded Goose";
const MITE: &str = "Haywire Mite";
const SAMWISE: &str = "Samwise Gamgee";
const WOLF: &str = "Young Wolf";
const LIONS: &str = "Savannah Lions";
const FIRST_ABILITY: usize = 0;
const GOOSE_GREEN_MANA: usize = 5;
const STARTING_LIFE: i32 = 20;

// CR 509.1b
#[test]
fn carrion_feeder_cant_block() {
    let mut state = game();
    let lions = permanent(&mut state, ALICE, LIONS);
    let feeder = permanent(&mut state, BOB, FEEDER);
    let wolf = permanent(&mut state, BOB, WOLF);
    attack_bob(&mut state, &[lions]);

    assert!(block(&mut state, BOB, feeder, lions).is_err());
    block(&mut state, BOB, wolf, lions).unwrap();
}

#[test]
fn carrion_feeder_gets_a_counter_for_a_sacrificed_creature() {
    let mut state = game();
    let feeder = permanent(&mut state, ALICE, FEEDER);
    let lions = permanent(&mut state, ALICE, LIONS);

    activate_ability(&mut state, ALICE, feeder, FIRST_ABILITY, vec![], &[]).unwrap();
    choose(&mut state, ALICE, LIONS);
    assert_eq!(graveyard(&state, ALICE), vec![lions]);
    resolve(&mut state);

    assert_eq!(plus_one_counters(&state, feeder), 1);
    assert_eq!(power_toughness(&state, feeder), (2, 2));
}

#[test]
fn carrion_feeder_needs_a_creature_to_sacrifice() {
    let mut state = game();
    let feeder = permanent(&mut state, ALICE, FEEDER);
    food(&mut state, ALICE);

    activate_ability(&mut state, ALICE, feeder, FIRST_ABILITY, vec![], &[]).unwrap();
    choose(&mut state, ALICE, FEEDER);
    resolve(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![feeder]);
    assert_eq!(foods(&state, ALICE), 1);
}

#[test]
fn cauldron_familiar_drains_each_opponent_as_it_enters() {
    let mut state = game();
    let familiar = in_hand(&mut state, ALICE, FAMILIAR);
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, familiar, vec![]).unwrap();
    settle(&mut state);

    assert!(is_on_battlefield(&state, familiar));
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 1);
}

// CR 113.6: the ability functions in the graveyard.
#[test]
fn cauldron_familiar_returns_from_the_graveyard_for_a_food() {
    let mut state = game();
    let familiar = in_graveyard(&mut state, ALICE, FAMILIAR);
    food(&mut state, ALICE);

    activate_ability(&mut state, ALICE, familiar, FIRST_ABILITY, vec![], &[]).unwrap();
    answer_first(&mut state);
    assert_eq!(foods(&state, ALICE), 0);
    settle(&mut state);

    assert!(is_on_battlefield(&state, familiar));
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}

#[test]
fn cauldron_familiar_stays_in_the_graveyard_with_no_food() {
    let mut state = game();
    let familiar = in_graveyard(&mut state, ALICE, FAMILIAR);
    food(&mut state, BOB);

    assert!(activate_ability(&mut state, ALICE, familiar, FIRST_ABILITY, vec![], &[]).is_err());
    assert_eq!(graveyard(&state, ALICE), vec![familiar]);
}

#[test]
fn cauldron_familiar_on_the_battlefield_has_no_ability_to_activate() {
    let mut state = game();
    let familiar = permanent(&mut state, ALICE, FAMILIAR);
    food(&mut state, ALICE);

    assert!(activate_ability(&mut state, ALICE, familiar, FIRST_ABILITY, vec![], &[]).is_err());
    let zone = state.find_zone(familiar).map(|(zone, _)| zone);
    assert_eq!(zone, Some(ZoneType::Battlefield));
}

#[test]
fn gilded_goose_creates_a_food_as_it_enters() {
    let mut state = game();
    let goose = in_hand(&mut state, ALICE, GOOSE);
    add_mana(&mut state, ALICE, ManaType::Green, 1);

    cast(&mut state, ALICE, goose, vec![]).unwrap();
    settle(&mut state);

    assert_eq!(foods(&state, ALICE), 1);
}

#[test]
fn gilded_goose_creates_a_food_for_two_mana() {
    let mut state = game();
    let goose = permanent(&mut state, ALICE, GOOSE);
    add_mana(&mut state, ALICE, ManaType::Green, 2);
    let payment = [paid(ManaType::Green, 1), paid(ManaType::Green, 1)];

    activate_ability(&mut state, ALICE, goose, FIRST_ABILITY, vec![], &payment).unwrap();
    resolve(&mut state);

    assert_eq!(foods(&state, ALICE), 1);
    assert!(state.objects[&goose].tapped);
}

// CR 605.1a: the ability is a mana ability, so it resolves at once.
#[test]
fn gilded_goose_sacrifices_a_food_for_mana_of_any_color() {
    let mut state = game();
    let goose = permanent(&mut state, ALICE, GOOSE);
    food(&mut state, ALICE);

    activate_mana_ability(&mut state, ALICE, goose, GOOSE_GREEN_MANA).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Green), 1);
    assert_eq!(foods(&state, ALICE), 0);
    assert!(state.stack.is_empty());
}

#[test]
fn gilded_goose_adds_no_mana_with_no_food() {
    let mut state = game();
    let goose = permanent(&mut state, ALICE, GOOSE);

    assert!(activate_mana_ability(&mut state, ALICE, goose, GOOSE_GREEN_MANA).is_err());
    assert!(!state.objects[&goose].tapped);
}

#[test]
fn gilded_goose_spends_a_tapped_food_before_an_untapped_one() {
    let mut state = game();
    let goose = permanent(&mut state, ALICE, GOOSE);
    let untapped = food(&mut state, ALICE);
    let tapped = food(&mut state, ALICE);
    state.objects.get_mut(&tapped).unwrap().tapped = true;

    activate_mana_ability(&mut state, ALICE, goose, GOOSE_GREEN_MANA).unwrap();

    assert!(is_on_battlefield(&state, untapped));
    assert!(!is_on_battlefield(&state, tapped));
}

#[test]
fn haywire_mite_gains_two_life_when_it_dies() {
    let mut state = game();
    let mite = permanent(&mut state, ALICE, MITE);

    state.sacrifice(ALICE, mite);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
}

#[test]
fn haywire_mite_exiles_a_noncreature_enchantment() {
    let mut state = game();
    let mite = permanent(&mut state, ALICE, MITE);
    let ritual = permanent(&mut state, BOB, "Birthing Ritual");
    add_mana(&mut state, ALICE, ManaType::Green, 1);

    activate_ability(
        &mut state,
        ALICE,
        mite,
        FIRST_ABILITY,
        vec![object(ritual)],
        &[],
    )
    .unwrap();
    settle(&mut state);

    assert!(state.exile.contains(&ritual));
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
}

#[test]
fn haywire_mite_cant_target_an_artifact_creature() {
    let mut state = game();
    let mite = permanent(&mut state, ALICE, MITE);
    let other = permanent(&mut state, BOB, MITE);
    add_mana(&mut state, ALICE, ManaType::Green, 1);

    let activation = activate_ability(
        &mut state,
        ALICE,
        mite,
        FIRST_ABILITY,
        vec![object(other)],
        &[],
    );

    assert!(activation.is_err());
    assert!(is_on_battlefield(&state, mite));
}

#[test]
fn samwise_creates_a_food_for_another_nontoken_creature_only() {
    let mut state = game();
    permanent(&mut state, ALICE, SAMWISE);
    let ajani = in_hand(&mut state, ALICE, "Ajani, Nacatl Pariah");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, ajani, vec![]).unwrap();
    settle(&mut state);

    // Ajani is a nontoken creature. The Cat Warrior he creates is a token.
    assert_eq!(foods(&state, ALICE), 1);
}

#[test]
fn samwise_creates_no_food_for_himself_or_for_an_opponent() {
    let mut state = game();
    let samwise = in_hand(&mut state, ALICE, SAMWISE);
    permanent(&mut state, BOB, SAMWISE);
    add_mana(&mut state, ALICE, ManaType::Green, 1);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, samwise, vec![]).unwrap();
    settle(&mut state);

    assert_eq!(foods(&state, ALICE), 0);
    assert_eq!(foods(&state, BOB), 0);
}

// CR 700.6
#[test]
fn samwise_returns_a_historic_card_for_three_foods() {
    let mut state = game();
    let samwise = permanent(&mut state, ALICE, SAMWISE);
    let legend = in_graveyard(&mut state, ALICE, "Yawgmoth, Thran Physician");
    for _ in 0..3 {
        food(&mut state, ALICE);
    }

    activate_ability(
        &mut state,
        ALICE,
        samwise,
        FIRST_ABILITY,
        vec![object(legend)],
        &[],
    )
    .unwrap();
    for _ in 0..3 {
        answer_first(&mut state);
    }
    assert_eq!(foods(&state, ALICE), 0);
    resolve(&mut state);

    assert_eq!(hand(&state, ALICE), vec![legend]);
}

#[test]
fn samwise_returns_an_artifact_and_not_a_plain_creature() {
    let mut state = game();
    let samwise = permanent(&mut state, ALICE, SAMWISE);
    let wolf = in_graveyard(&mut state, ALICE, WOLF);
    let mite = in_graveyard(&mut state, ALICE, MITE);
    for _ in 0..3 {
        food(&mut state, ALICE);
    }

    let plain = activate_ability(
        &mut state,
        ALICE,
        samwise,
        FIRST_ABILITY,
        vec![object(wolf)],
        &[],
    );
    assert!(plain.is_err());
    activate_ability(
        &mut state,
        ALICE,
        samwise,
        FIRST_ABILITY,
        vec![object(mite)],
        &[],
    )
    .unwrap();
}

#[test]
fn samwise_needs_three_foods() {
    let mut state = game();
    let samwise = permanent(&mut state, ALICE, SAMWISE);
    let legend = in_graveyard(&mut state, ALICE, SAMWISE);
    food(&mut state, ALICE);
    food(&mut state, ALICE);

    let activation = activate_ability(
        &mut state,
        ALICE,
        samwise,
        FIRST_ABILITY,
        vec![object(legend)],
        &[],
    );

    assert!(activation.is_err());
    assert_eq!(foods(&state, ALICE), 2);
}
