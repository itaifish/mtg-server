use super::card_by_name;
use super::tests_decklists::{ELDRAZI_MAIN, ELDRAZI_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 922805) on 2026-12-18.
#[test]
fn every_new_eldrazi_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Cavern of Souls", "89ca686a-7c72-4d8f-9290-e89635624a83", "As this land enters, choose a creature type.\n{T}: Add {C}.\n{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen type, and that spell can't be countered."),
        ("Eldrazi Linebreaker", "db432387-58d3-4473-9442-b5b586dbea38", "Devoid (This card has no color.)\nTrample\nAt the beginning of combat on your turn, target creature you control gains haste and gets +X/+0 until end of turn, where X is the number of Eldrazi you control."),
        ("It That Heralds the End", "c14ac951-329d-452b-be75-5c72166cd9c7", "Colorless spells you cast with mana value 7 or greater cost {1} less to cast.\nOther colorless creatures you control get +1/+1."),
        ("Secluded Courtyard", "79ba18fd-f184-43c1-86df-56ee18ce806c", "As this land enters, choose a creature type.\n{T}: Add {C}.\n{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen type or activate an ability of a creature source of the chosen type."),
        ("Sire of Seven Deaths", "a15547d0-bbcb-41ee-a9ae-8325a9e7fe1f", "Reach, first strike\nVigilance, menace\nTrample, lifelink\nWard—Pay 7 life."),
        ("Unclaimed Territory", "584b15f2-6ae9-413a-8b8d-9244dbea4878", "As this land enters, choose a creature type.\n{T}: Add {C}.\n{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen type."),
        ("Warping Wail", "c8b9fa02-0a0c-4a87-9a00-3c1c7e2f4bfd", "({C} represents colorless mana.)\nChoose one —\n• Exile target creature with power or toughness 1 or less.\n• Counter target sorcery spell.\n• Create a 1/1 colorless Eldrazi Scion creature token. It has \"Sacrifice this token: Add {C}.\""),
        ("Wastescape Battlemage", "3cc6475d-aae9-4592-a26b-0fbb4269759d", "Kicker {G} and/or {1}{U}\nWhen you cast this spell, if it was kicked with its {G} kicker, exile target artifact or enchantment an opponent controls.\nWhen you cast this spell, if it was kicked with its {1}{U} kicker, return target creature an opponent controls to its owner's hand."),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_eldrazi_list_has_an_oracle_id_and_text() {
    for (name, _) in ELDRAZI_MAIN.iter().chain(ELDRAZI_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
