use mtg_bots_contract::constants::LIST_MAX_TOKENS;

use super::bot_list::{distinct_entries, validate_bot_deck, BotListError, BOT_LIST_MAX_ENTRIES};
use super::format::Format;
use super::loader::DeckEntry;
use super::validation::{validate_deck, DeckError};
use crate::cards::registry_cards;
use crate::game::card::Supertype;

const COPIES: u32 = 1;
const ISLAND: &str = "Island";

fn entry(name: &str, count: u32) -> DeckEntry {
    DeckEntry {
        card_name: name.to_owned(),
        count,
    }
}

/// `count` singletons of different nonbasic registry cards that Modern
/// allows, then Islands up to sixty cards.
pub(crate) fn singletons(count: usize) -> Vec<DeckEntry> {
    let mut main: Vec<DeckEntry> = registry_cards()
        .iter()
        .filter(|card| !card.supertypes.contains(&Supertype::Basic))
        .filter(|card| {
            validate_deck(
                Format::Modern,
                &[entry(&card.name, COPIES), entry(ISLAND, 59)],
                &[],
            )
            .is_ok()
        })
        .take(count)
        .map(|card| entry(&card.name, COPIES))
        .collect();
    let cards: u32 = main.iter().map(|entry| entry.count).sum();
    main.push(entry(ISLAND, 60_u32.saturating_sub(cards).max(1)));
    main
}

#[test]
fn the_limit_is_the_contract_list_segment() {
    assert_eq!(BOT_LIST_MAX_ENTRIES, LIST_MAX_TOKENS);
}

#[test]
fn a_list_at_the_limit_is_accepted() {
    let main = singletons(BOT_LIST_MAX_ENTRIES - 1);
    assert_eq!(distinct_entries(&main, &[]), BOT_LIST_MAX_ENTRIES);
    assert_eq!(validate_bot_deck(Format::Modern, &main, &[]), Ok(()));
}

#[test]
fn a_legal_list_past_the_limit_has_a_named_error() {
    let main = singletons(BOT_LIST_MAX_ENTRIES);
    assert_eq!(validate_deck(Format::Modern, &main, &[]), Ok(()));
    assert_eq!(
        validate_bot_deck(Format::Modern, &main, &[]),
        Err(BotListError::TooWide {
            entries: BOT_LIST_MAX_ENTRIES + 1,
            max: BOT_LIST_MAX_ENTRIES,
        })
    );
}

#[test]
fn the_main_deck_and_sideboard_count_apart() {
    let main = [entry(ISLAND, 56), entry("Lightning Bolt", 4)];
    let sideboard = [entry("Lightning Bolt", 0), entry("Island", 1)];
    assert_eq!(distinct_entries(&main, &sideboard), 3);
}

#[test]
fn an_illegal_list_keeps_its_format_error() {
    let small = [entry(ISLAND, 10)];
    assert!(matches!(
        validate_bot_deck(Format::Modern, &small, &[]),
        Err(BotListError::Illegal(DeckError::MainDeckTooSmall { .. }))
    ));
}
