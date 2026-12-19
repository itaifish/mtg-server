use super::card_by_name;
use super::tests_decklists::{REANIMATOR_MAIN, REANIMATOR_SIDEBOARD};

const MAIN_DECK_SIZE: u32 = 60;
const SIDEBOARD_SIZE: u32 = 15;
/// CR 100.2a: at most four copies of a card other than a basic land.
const MAX_COPIES: u32 = 4;
const BASIC_LANDS: [&str; 3] = ["Island", "Plains", "Swamp"];

fn total(list: &[(&str, u32)]) -> u32 {
    list.iter().map(|(_, count)| count).sum()
}

#[test]
fn the_reanimator_list_has_sixty_cards_and_fifteen_in_the_sideboard() {
    assert_eq!(total(&REANIMATOR_MAIN), MAIN_DECK_SIZE);
    assert_eq!(total(&REANIMATOR_SIDEBOARD), SIDEBOARD_SIZE);
}

#[test]
fn the_reanimator_list_has_at_most_four_of_each_card_across_both_lists() {
    let mut names: Vec<&str> = REANIMATOR_MAIN
        .iter()
        .chain(REANIMATOR_SIDEBOARD.iter())
        .map(|(name, _)| *name)
        .collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        let copies: u32 = REANIMATOR_MAIN
            .iter()
            .chain(REANIMATOR_SIDEBOARD.iter())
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
fn every_reanimator_card_is_registered() {
    for (name, _) in REANIMATOR_MAIN.iter().chain(REANIMATOR_SIDEBOARD.iter()) {
        assert!(card_by_name(name).is_some(), "{name}");
    }
}
