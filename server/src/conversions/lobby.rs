use mtg_server_sdk::model as api;

use crate::deck::format::Format;
use crate::deck::loader::DeckEntry;
use crate::game::state::{GameStatus, TimeBank};
use crate::store::GameListItem;

/// Guards the server against a decklist that asks for millions of card
/// objects. No supported format comes close to this many cards.
const MAX_DECK_CARDS: u32 = 1000;
/// The `Decklist` shape in the Smithy model has the same bound.
const MAX_DECK_ENTRIES: usize = 250;
/// CR 100.4a: a Constructed sideboard has at most 15 cards.
const MAX_SIDEBOARD_CARDS: u32 = 15;
const MIN_ENTRY_COUNT: u32 = 1;

impl From<GameStatus> for api::GameStatus {
    fn from(status: GameStatus) -> Self {
        match status {
            GameStatus::WaitingForPlayers => Self::WaitingForPlayers,
            GameStatus::ChoosingPlayOrder => Self::ChoosingPlayOrder,
            GameStatus::ResolvingMulligans => Self::Mulligan,
            GameStatus::InProgress => Self::InProgress,
            GameStatus::Finished => Self::Finished,
        }
    }
}

impl From<api::GameStatus> for GameStatus {
    fn from(status: api::GameStatus) -> Self {
        match status {
            api::GameStatus::WaitingForPlayers => Self::WaitingForPlayers,
            api::GameStatus::ChoosingPlayOrder => Self::ChoosingPlayOrder,
            api::GameStatus::Mulligan => Self::ResolvingMulligans,
            api::GameStatus::InProgress => Self::InProgress,
            api::GameStatus::Finished => Self::Finished,
        }
    }
}

impl From<api::GameFormat> for Format {
    fn from(format: api::GameFormat) -> Self {
        match format {
            api::GameFormat::Standard => Self::Standard,
            api::GameFormat::Modern => Self::Modern,
            api::GameFormat::Legacy => Self::Legacy,
            api::GameFormat::Vintage => Self::Vintage,
            api::GameFormat::Commander => Self::Commander,
            api::GameFormat::Pioneer => Self::Pioneer,
            api::GameFormat::Pauper => Self::Pauper,
            api::GameFormat::Draft => Self::Draft,
        }
    }
}

impl From<&api::TimeBank> for TimeBank {
    fn from(bank: &api::TimeBank) -> Self {
        match bank {
            api::TimeBank::TenMinutes => Self::Ten,
            api::TimeBank::TwentyFiveMinutes => Self::TwentyFive,
            api::TimeBank::FiftyMinutes => Self::Fifty,
        }
    }
}

impl From<Format> for api::GameFormat {
    fn from(format: Format) -> Self {
        match format {
            Format::Standard => Self::Standard,
            Format::Modern => Self::Modern,
            Format::Legacy => Self::Legacy,
            Format::Vintage => Self::Vintage,
            Format::Commander => Self::Commander,
            Format::Pioneer => Self::Pioneer,
            Format::Pauper => Self::Pauper,
            Format::Draft => Self::Draft,
        }
    }
}

impl From<GameListItem> for api::GameSummary {
    fn from(game: GameListItem) -> Self {
        Self {
            game_id: game.game_id,
            name: game.name,
            status: game.status.into(),
            player_count: game.player_count,
            format: game.format.into(),
        }
    }
}

/// The card name and count of one decklist entry from a client.
pub fn entry_parts(entry: &api::DecklistEntry) -> (&str, i32) {
    (entry.card_name.as_str(), *entry.count.inner())
}

/// Checks the card counts of a decklist from a client. The error is a message
/// for that client.
pub fn deck_entries<'a, I>(decklist: I) -> Result<Vec<DeckEntry>, String>
where
    I: IntoIterator<Item = (&'a str, i32)>,
    I::IntoIter: ExactSizeIterator,
{
    checked_entries(
        decklist.into_iter(),
        MAX_DECK_ENTRIES,
        MAX_DECK_CARDS,
        "a deck",
    )
}

/// Checks the sideboard. The error is a message for that client.
pub fn sideboard_entries<'a, I>(sideboard: I) -> Result<Vec<DeckEntry>, String>
where
    I: IntoIterator<Item = (&'a str, i32)>,
    I::IntoIter: ExactSizeIterator,
{
    checked_entries(
        sideboard.into_iter(),
        MAX_SIDEBOARD_CARDS as usize,
        MAX_SIDEBOARD_CARDS,
        "a sideboard",
    )
}

fn checked_entries<'a>(
    decklist: impl ExactSizeIterator<Item = (&'a str, i32)>,
    max_entries: usize,
    limit: u32,
    label: &str,
) -> Result<Vec<DeckEntry>, String> {
    if decklist.len() > max_entries {
        return Err(format!("{label} can list at most {max_entries} entries"));
    }

    let mut total: u32 = 0;
    let mut entries = Vec::with_capacity(decklist.len());

    for (card_name, count) in decklist {
        let count = u32::try_from(count)
            .ok()
            .filter(|count| *count >= MIN_ENTRY_COUNT)
            .ok_or_else(|| format!("count for {card_name} must be at least {MIN_ENTRY_COUNT}"))?;
        total = total
            .checked_add(count)
            .filter(|total| *total <= limit)
            .ok_or_else(|| format!("{label} can hold at most {limit} cards"))?;
        entries.push(DeckEntry {
            card_name: card_name.to_string(),
            count,
        });
    }

    Ok(entries)
}
