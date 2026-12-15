use super::card_by_name;
use super::tests_decklists::{AFFINITY_MAIN, AFFINITY_SIDEBOARD};

const MAIN_DECK_SIZE: u32 = 60;
const SIDEBOARD_SIZE: u32 = 15;
/// CR 100.2a: at most four copies of a card other than a basic land.
const MAX_COPIES: u32 = 4;
const BASIC_LANDS: [&str; 1] = ["Island"];
/// The cards of the list the registry does not hold yet.
const NOT_REGISTERED: [&str; 1] = ["Salvage Titan"];

fn total(list: &[(&str, u32)]) -> u32 {
    list.iter().map(|(_, count)| count).sum()
}

#[test]
fn the_affinity_list_has_sixty_cards_and_fifteen_in_the_sideboard() {
    assert_eq!(total(&AFFINITY_MAIN), MAIN_DECK_SIZE);
    assert_eq!(total(&AFFINITY_SIDEBOARD), SIDEBOARD_SIZE);
}

#[test]
fn the_affinity_list_has_at_most_four_of_each_card_across_both_lists() {
    let mut names: Vec<&str> = AFFINITY_MAIN
        .iter()
        .chain(&AFFINITY_SIDEBOARD)
        .map(|(name, _)| *name)
        .collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        let copies: u32 = AFFINITY_MAIN
            .iter()
            .chain(&AFFINITY_SIDEBOARD)
            .filter(|(listed, _)| *listed == name)
            .map(|(_, count)| count)
            .sum();
        assert!(
            BASIC_LANDS.contains(&name) || copies <= MAX_COPIES,
            "{name} has {copies} copies"
        );
    }
}

#[test]
fn every_affinity_card_but_the_listed_ones_is_registered() {
    for (name, _) in AFFINITY_MAIN.iter().chain(&AFFINITY_SIDEBOARD) {
        assert_eq!(
            card_by_name(name).is_some(),
            !NOT_REGISTERED.contains(name),
            "{name}"
        );
    }
}
