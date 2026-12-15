use super::builders::{
    cost, has_type, mana_dork, mana_type_letter, on_battlefield, vanilla, G, M1, MANA_TYPE_LETTERS,
    U,
};
use crate::game::ability::AbilityEffect;
use crate::game::card::{CardDefinition, CardType};
use crate::game::event::card_matches_filters;
use crate::game::mana::{Color, ManaProduction, ManaType};
use crate::game::zone::ZoneType;

const CARD_TYPES: [CardType; 9] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Sorcery,
    CardType::Tribal,
];

const MANA_TYPES: [ManaType; 6] = [
    ManaType::White,
    ManaType::Blue,
    ManaType::Black,
    ManaType::Red,
    ManaType::Green,
    ManaType::Colorless,
];

/// Fails to compile when `ManaType` gains a variant, which is the cue to add
/// it to `MANA_TYPES` above and to `MANA_TYPE_LETTERS`.
fn assert_mana_types_is_complete(mana_type: ManaType) {
    match mana_type {
        ManaType::White
        | ManaType::Blue
        | ManaType::Black
        | ManaType::Red
        | ManaType::Green
        | ManaType::Colorless => {}
    }
}

fn blue_dork() -> CardDefinition {
    mana_dork(
        "Test Dork",
        "test-oracle-id",
        cost(&[U]),
        &[Color::Blue],
        &["Merfolk", "Druid"],
        ManaType::Blue,
    )
}

#[test]
fn every_mana_type_has_a_letter() {
    for mana_type in MANA_TYPES {
        assert_mana_types_is_complete(mana_type);
        assert!(!mana_type_letter(mana_type).is_empty());
    }
    assert_eq!(MANA_TYPE_LETTERS.len(), MANA_TYPES.len());
}

#[test]
fn mana_type_letters_match_the_mana_symbols() {
    assert_eq!(mana_type_letter(ManaType::White), "W");
    assert_eq!(mana_type_letter(ManaType::Blue), "U");
    assert_eq!(mana_type_letter(ManaType::Black), "B");
    assert_eq!(mana_type_letter(ManaType::Red), "R");
    assert_eq!(mana_type_letter(ManaType::Green), "G");
    assert_eq!(mana_type_letter(ManaType::Colorless), "C");
}

#[test]
fn mana_dork_takes_its_colors_from_the_caller() {
    assert_eq!(blue_dork().colors, vec![Color::Blue]);
}

#[test]
fn mana_dork_rules_text_names_the_mana_it_adds() {
    assert_eq!(blue_dork().rules_text, "{T}: Add {U}.");
}

#[test]
fn mana_dork_taps_for_one_mana_of_the_given_type() {
    let dork = blue_dork();
    let activated = dork.abilities.activated_in(ZoneType::Battlefield);
    assert_eq!(activated.len(), 1);
    assert!(activated[0].is_mana_ability);
    match &activated[0].effect {
        AbilityEffect::AddMana(produced) => {
            assert_eq!(produced, &vec![ManaProduction::new(ManaType::Blue, 1)]);
        }
        AbilityEffect::AddManaConditional { .. }
        | AbilityEffect::AddManaWithEffect { .. }
        | AbilityEffect::Effect(_) => {
            panic!("a mana dork adds mana")
        }
    }
}

#[test]
fn has_type_matches_only_cards_of_that_type() {
    let creature = vanilla(
        "Test Bear",
        "test-oracle-id",
        cost(&[M1, G]),
        &[],
        2,
        2,
        &[],
    );

    for card_type in CARD_TYPES {
        assert_eq!(
            card_matches_filters(&creature, &[has_type(card_type)]),
            card_type == CardType::Creature,
            "{card_type:?}"
        );
    }
}

#[test]
fn on_battlefield_keys_the_abilities_by_the_battlefield() {
    let by_zone = on_battlefield(vec![1, 2]);
    assert_eq!(by_zone.len(), 1);
    assert_eq!(by_zone.get(&ZoneType::Battlefield), Some(&vec![1, 2]));
}
