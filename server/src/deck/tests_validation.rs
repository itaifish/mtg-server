use super::format::Format;
use super::loader::DeckEntry;
use super::validation::{validate_deck, DeckError};
use crate::cards::tests_decklists::{
    entries, BOROS_MAIN, BOROS_SIDEBOARD, TRON_MAIN, TRON_SIDEBOARD,
};

const MODERN: &str = "Modern";
const UNREGISTERED_CARD: &str = "Black Lotus";
const BANNED_CARD: &str = "Simian Spirit Guide";
const BOLT: &str = "Lightning Bolt";
const MOUNTAIN: &str = "Mountain";

fn entry(card_name: &str, count: u32) -> DeckEntry {
    DeckEntry {
        card_name: card_name.into(),
        count,
    }
}

fn with_entry(mut deck: Vec<DeckEntry>, card_name: &str, count: u32) -> Vec<DeckEntry> {
    deck.push(entry(card_name, count));
    deck
}

fn boros_main() -> Vec<DeckEntry> {
    entries(&BOROS_MAIN)
}

#[test]
fn both_preset_decks_are_legal_in_modern() {
    let presets = [
        (entries(&BOROS_MAIN), entries(&BOROS_SIDEBOARD)),
        (entries(&TRON_MAIN), entries(&TRON_SIDEBOARD)),
    ];

    for (main, sideboard) in presets {
        assert_eq!(validate_deck(Format::Modern, &main, &sideboard), Ok(()));
    }
}

#[test]
fn modern_rejects_each_broken_rule() {
    let cases = [
        (
            vec![entry(MOUNTAIN, 59)],
            Vec::new(),
            DeckError::MainDeckTooSmall {
                format: MODERN,
                min: 60,
                count: 59,
            },
        ),
        (
            vec![entry(MOUNTAIN, 60)],
            vec![entry(MOUNTAIN, 16)],
            DeckError::SideboardTooLarge {
                format: MODERN,
                max: 15,
                count: 16,
            },
        ),
        (
            vec![entry(MOUNTAIN, 55), entry(BOLT, 5)],
            Vec::new(),
            DeckError::TooManyCopies {
                card: BOLT.into(),
                format: MODERN,
                max: 4,
                count: 5,
            },
        ),
        (
            vec![entry(MOUNTAIN, 57), entry(BOLT, 3)],
            vec![entry(BOLT, 2)],
            DeckError::TooManyCopies {
                card: BOLT.into(),
                format: MODERN,
                max: 4,
                count: 5,
            },
        ),
        (
            vec![entry(MOUNTAIN, 56), entry(BOLT, 2), entry(BOLT, 2)],
            vec![entry(BOLT, 1)],
            DeckError::TooManyCopies {
                card: BOLT.into(),
                format: MODERN,
                max: 4,
                count: 5,
            },
        ),
        (
            vec![entry(MOUNTAIN, 59), entry(BANNED_CARD, 1)],
            Vec::new(),
            DeckError::Banned {
                card: BANNED_CARD.into(),
                format: MODERN,
            },
        ),
        (
            vec![entry(MOUNTAIN, 60)],
            vec![entry(BANNED_CARD, 1)],
            DeckError::Banned {
                card: BANNED_CARD.into(),
                format: MODERN,
            },
        ),
        (
            vec![entry(MOUNTAIN, 59), entry(UNREGISTERED_CARD, 1)],
            Vec::new(),
            DeckError::UnknownCard {
                card: UNREGISTERED_CARD.into(),
            },
        ),
    ];

    for (main, sideboard, expected) in cases {
        assert_eq!(
            validate_deck(Format::Modern, &main, &sideboard),
            Err(expected)
        );
    }
}

#[test]
fn basic_lands_have_no_copy_limit() {
    let main = vec![entry(MOUNTAIN, 30), entry("Plains", 26), entry("Wastes", 4)];
    let sideboard = vec![entry("Wastes", 15)];

    assert_eq!(validate_deck(Format::Modern, &main, &sideboard), Ok(()));
}

#[test]
fn the_first_unknown_card_is_named() {
    let main = with_entry(
        with_entry(boros_main(), UNREGISTERED_CARD, 1),
        "Mox Pearl",
        1,
    );

    let error = validate_deck(Format::Modern, &main, &[]).unwrap_err();

    assert_eq!(
        error,
        DeckError::UnknownCard {
            card: UNREGISTERED_CARD.into()
        }
    );
}

#[test]
fn messages_name_the_card_and_the_rule() {
    let cases = [
        (
            vec![entry(MOUNTAIN, 59)],
            "a Modern main deck needs at least 60 cards, and this one has 59",
        ),
        (
            vec![entry(MOUNTAIN, 55), entry(BOLT, 5)],
            "Lightning Bolt: a Modern deck can have at most 4 copies of a card other than a basic land, counting the sideboard, and this one has 5",
        ),
        (
            vec![entry(MOUNTAIN, 59), entry(BANNED_CARD, 1)],
            "Simian Spirit Guide is banned in Modern",
        ),
        (
            vec![entry(MOUNTAIN, 59), entry(UNREGISTERED_CARD, 1)],
            "Black Lotus is not a card this server can play",
        ),
    ];

    for (main, expected) in cases {
        let error = validate_deck(Format::Modern, &main, &[]).unwrap_err();
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn standard_accepts_a_deck_modern_rejects() {
    let main = vec![entry(MOUNTAIN, 10), entry(BOLT, 5), entry(BANNED_CARD, 1)];

    assert_eq!(validate_deck(Format::Standard, &main, &[]), Ok(()));
}

#[test]
fn only_modern_has_deck_rules() {
    let formats_with_rules: Vec<Format> = [
        Format::Standard,
        Format::Modern,
        Format::Legacy,
        Format::Vintage,
        Format::Commander,
        Format::Pioneer,
        Format::Pauper,
        Format::Draft,
    ]
    .into_iter()
    .filter(|format| format.deck_rules().is_some())
    .collect();

    assert_eq!(formats_with_rules, vec![Format::Modern]);
}
