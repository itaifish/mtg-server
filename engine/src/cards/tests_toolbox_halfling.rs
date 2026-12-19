use super::tests_affinity_support::is_on_battlefield;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, cast, game, graveyard, in_hand, object, permanent, resolve, ALICE, BOB,
};
use super::tests_toolbox_support::{bob_has_priority, pool};
use crate::engine::actions::activate_mana_ability;
use crate::game::mana::ManaType;

const HALFLING: &str = "Delighted Halfling";
const SAMWISE: &str = "Samwise Gamgee";
const YAWGMOTH: &str = "Yawgmoth, Thran Physician";
const WOLF: &str = "Young Wolf";
const COLORLESS_MANA: usize = 0;
const BLACK_FOR_LEGENDS: usize = 3;
const GREEN_FOR_LEGENDS: usize = 5;

#[test]
fn delighted_halfling_adds_colorless_mana_that_pays_for_anything() {
    let mut state = game();
    let halfling = permanent(&mut state, ALICE, HALFLING);

    activate_mana_ability(&mut state, ALICE, halfling, COLORLESS_MANA).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Colorless), 1);
}

// CR 106.6: "Spend this mana only to cast a legendary spell".
#[test]
fn delighted_halfling_mana_pays_for_a_legendary_spell_only() {
    let mut state = game();
    let halfling = permanent(&mut state, ALICE, HALFLING);
    let wolf = in_hand(&mut state, ALICE, WOLF);
    let samwise = in_hand(&mut state, ALICE, SAMWISE);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    activate_mana_ability(&mut state, ALICE, halfling, GREEN_FOR_LEGENDS).unwrap();
    assert_eq!(pool(&state, ALICE, ManaType::Green), 0);
    assert!(cast(&mut state, ALICE, wolf, vec![]).is_err());

    cast(&mut state, ALICE, samwise, vec![]).unwrap();
    resolve(&mut state);
    assert!(is_on_battlefield(&state, samwise));
}

// CR 106.6: "and that spell can't be countered".
#[test]
fn a_legendary_spell_cast_with_delighted_halfling_mana_cant_be_countered() {
    let mut state = game();
    let halfling = permanent(&mut state, ALICE, HALFLING);
    let yawgmoth = in_hand(&mut state, ALICE, YAWGMOTH);
    let counter = in_hand(&mut state, BOB, "Counterspell");
    add_mana(&mut state, ALICE, ManaType::Black, 3);
    add_mana(&mut state, BOB, ManaType::Blue, 2);

    activate_mana_ability(&mut state, ALICE, halfling, BLACK_FOR_LEGENDS).unwrap();
    cast(&mut state, ALICE, yawgmoth, vec![]).unwrap();
    bob_has_priority(&mut state);
    cast(&mut state, BOB, counter, vec![object(yawgmoth)]).unwrap();
    settle(&mut state);

    assert!(is_on_battlefield(&state, yawgmoth));
    assert_eq!(graveyard(&state, BOB), vec![counter]);
}

#[test]
fn a_legendary_spell_cast_with_other_mana_can_be_countered() {
    let mut state = game();
    permanent(&mut state, ALICE, HALFLING);
    let yawgmoth = in_hand(&mut state, ALICE, YAWGMOTH);
    let counter = in_hand(&mut state, BOB, "Counterspell");
    add_mana(&mut state, ALICE, ManaType::Black, 4);
    add_mana(&mut state, BOB, ManaType::Blue, 2);

    cast(&mut state, ALICE, yawgmoth, vec![]).unwrap();
    bob_has_priority(&mut state);
    cast(&mut state, BOB, counter, vec![object(yawgmoth)]).unwrap();
    settle(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![yawgmoth]);
}
