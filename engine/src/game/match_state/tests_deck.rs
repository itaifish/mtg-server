use super::{DeckCard, MatchDeck};
use crate::cards::tests_decklists::{BOROS_MAIN, BOROS_SIDEBOARD};
use crate::deck::format::Format;

const BOLT: &str = "Lightning Bolt";
const HIGH_NOON: &str = "High Noon";
const MOUNTAIN: &str = "Mountain";
const SWAPPED: u32 = 2;

fn cards(list: &[(&str, u32)]) -> Vec<DeckCard> {
    list.iter()
        .map(|(name, count)| DeckCard {
            card_name: (*name).into(),
            count: *count,
        })
        .collect()
}

fn boros() -> MatchDeck {
    MatchDeck {
        main: cards(&BOROS_MAIN),
        sideboard: cards(&BOROS_SIDEBOARD),
    }
}

/// Moves `count` copies of `card_name` from one list to the other.
fn shift(from: &mut Vec<DeckCard>, to: &mut Vec<DeckCard>, card_name: &str, count: u32) {
    let source = from
        .iter_mut()
        .find(|card| card.card_name == card_name)
        .expect("the card is in the list");
    source.count -= count;
    from.retain(|card| card.count > 0);
    to.push(DeckCard {
        card_name: card_name.into(),
        count,
    });
}

#[test]
fn the_registered_deck_passes() {
    assert_eq!(boros().check_swap(&boros(), Format::Modern), Ok(()));
}

#[test]
fn swapping_cards_between_main_and_sideboard_passes() {
    let mut deck = boros();
    shift(&mut deck.main, &mut deck.sideboard, BOLT, SWAPPED);
    shift(&mut deck.sideboard, &mut deck.main, HIGH_NOON, SWAPPED);

    assert_eq!(deck.check_swap(&boros(), Format::Modern), Ok(()));
}

#[test]
fn a_card_that_was_not_registered_is_refused_by_name() {
    let mut deck = boros();
    deck.main.push(DeckCard {
        card_name: MOUNTAIN.into(),
        count: 1,
    });

    let message = deck
        .check_swap(&boros(), Format::Modern)
        .expect_err("an unregistered card is refused");

    assert!(message.contains(MOUNTAIN), "{message}");
}

#[test]
fn a_registered_card_that_went_missing_is_refused_by_name() {
    let mut deck = boros();
    deck.sideboard.retain(|card| card.card_name != HIGH_NOON);

    let message = deck
        .check_swap(&boros(), Format::Modern)
        .expect_err("a missing card is refused");

    assert!(message.contains(HIGH_NOON), "{message}");
}

#[test]
fn a_swap_that_shrinks_the_main_deck_below_sixty_is_refused() {
    let mut deck = boros();
    shift(&mut deck.main, &mut deck.sideboard, BOLT, SWAPPED);

    let message = deck
        .check_swap(&boros(), Format::Modern)
        .expect_err("a 58-card main deck is refused");

    assert!(message.contains("at least 60"), "{message}");
}

#[test]
fn a_format_without_deck_rules_still_needs_the_registered_cards() {
    let mut deck = boros();
    deck.main.push(DeckCard {
        card_name: MOUNTAIN.into(),
        count: 1,
    });

    assert!(deck.check_swap(&boros(), Format::Standard).is_err());
}
