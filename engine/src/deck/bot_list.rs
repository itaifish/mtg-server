//! The product limit on a list a bot plays or plays against: the bot reads
//! the agent's list as one deck token per distinct entry, and the bot
//! contract's observation has room for `LIST_MAX_TOKENS` of them.

use std::collections::BTreeSet;

use thiserror::Error;

use super::format::Format;
use super::loader::DeckEntry;
use super::validation::{validate_deck, DeckError};

/// The most distinct entries a list in a game with a bot can have, main deck
/// and sideboard counted apart. It equals `LIST_MAX_TOKENS` in
/// `bots/contract/schema.json`, which a test checks.
pub const BOT_LIST_MAX_ENTRIES: usize = 128;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BotListError {
    #[error(transparent)]
    Illegal(#[from] DeckError),
    #[error("a deck for a game with a bot can have at most {max} distinct cards, main deck and sideboard counted apart, and this one has {entries}")]
    TooWide { entries: usize, max: usize },
}

/// The distinct cards of the main deck plus the distinct cards of the
/// sideboard.
pub fn distinct_entries(main: &[DeckEntry], sideboard: &[DeckEntry]) -> usize {
    let distinct = |entries: &[DeckEntry]| {
        entries
            .iter()
            .filter(|entry| entry.count > 0)
            .map(|entry| entry.card_name.as_str())
            .collect::<BTreeSet<&str>>()
            .len()
    };
    distinct(main) + distinct(sideboard)
}

/// Checks a deck for a game with a bot: the rules of `format`, then the
/// product limit on distinct entries.
pub fn validate_bot_deck(
    format: Format,
    main: &[DeckEntry],
    sideboard: &[DeckEntry],
) -> Result<(), BotListError> {
    validate_deck(format, main, sideboard)?;
    let entries = distinct_entries(main, sideboard);
    if entries > BOT_LIST_MAX_ENTRIES {
        return Err(BotListError::TooWide {
            entries,
            max: BOT_LIST_MAX_ENTRIES,
        });
    }
    Ok(())
}
