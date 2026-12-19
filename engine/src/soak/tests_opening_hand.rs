use super::opening_hand::ManaCount;
use crate::engine::actions::tests_support::registered;
use crate::game::card::CardDefinition;

const FOREST: &str = "Forest";
const MDFC: &str = "Sea Gate Restoration";
const MOX: &str = "Mox Opal";
const BLOOM: &str = "Lotus Bloom";
const RITUAL: &str = "Pyretic Ritual";
const SPELL: &str = "Lightning Bolt";

const LAND_DECK: ManaCount = ManaCount {
    lands: 20,
    mana: 24,
};
const LANDLESS_DECK: ManaCount = ManaCount { lands: 0, mana: 20 };

fn count(names: &[&str]) -> ManaCount {
    let cards: Vec<CardDefinition> = names.iter().map(|name| registered(name)).collect();
    ManaCount::of(&cards)
}

#[test]
fn lands_count_as_lands_and_mana() {
    let hand = count(&[FOREST, FOREST, SPELL]);

    assert_eq!((hand.lands, hand.mana), (2, 2));
    assert!(hand.is_keepable(LAND_DECK));
}

#[test]
fn a_modal_card_with_a_land_face_counts_as_mana_and_not_as_a_land() {
    let hand = count(&[MDFC, SPELL]);

    assert_eq!((hand.lands, hand.mana), (0, 1));
}

#[test]
fn a_free_mana_artifact_counts_as_mana() {
    let hand = count(&[FOREST, MOX, SPELL]);

    assert_eq!((hand.lands, hand.mana), (1, 2));
}

#[test]
fn a_ritual_and_a_suspend_only_card_do_not_count_as_mana() {
    let hand = count(&[FOREST, RITUAL, BLOOM, SPELL]);

    assert_eq!(hand.mana, 1);
}

#[test]
fn a_deck_with_lands_counts_the_lands_of_its_hand() {
    let hand = count(&[FOREST, MOX, MDFC, SPELL, SPELL, SPELL, SPELL]);

    assert!(!hand.is_keepable(LAND_DECK));
}

#[test]
fn a_landless_deck_counts_the_mana_cards_of_its_hand() {
    let two = count(&[MDFC, MDFC, SPELL, SPELL, SPELL, SPELL, SPELL]);
    let one = count(&[MDFC, SPELL, SPELL, SPELL, SPELL, SPELL, SPELL]);

    assert!(two.is_keepable(LANDLESS_DECK));
    assert!(!one.is_keepable(LANDLESS_DECK));
}

#[test]
fn six_lands_go_back_in_either_deck() {
    let hand = count(&[FOREST, FOREST, FOREST, FOREST, FOREST, FOREST, MDFC]);

    assert!(!hand.is_keepable(LAND_DECK));
    assert!(!hand.is_keepable(LANDLESS_DECK));
}

#[test]
fn the_landless_belcher_list_is_built_on_other_mana() {
    let belcher = count(&[MDFC, MDFC, MDFC, SPELL]);
    let hand = count(&[MDFC, MDFC]);

    assert!(hand.is_keepable(belcher));
    assert!(!hand.is_keepable(LAND_DECK));
}
