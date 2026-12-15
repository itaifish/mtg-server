use mtg_server_sdk::model as api;

use crate::deck::loader::DeckEntry;
use crate::game::state::GameStatus;
use crate::store::GameListItem;

/// Guards the server against a decklist that asks for millions of card
/// objects. No supported format comes close to this many cards.
const MAX_DECK_CARDS: u32 = 1000;
/// CR 100.4a: a Constructed sideboard has at most 15 cards.
pub const MAX_SIDEBOARD_CARDS: u32 = 15;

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

impl From<GameListItem> for api::GameSummary {
    fn from(game: GameListItem) -> Self {
        Self {
            game_id: game.game_id,
            name: game.name,
            status: game.status.into(),
            player_count: game.player_count,
            format: api::GameFormat::Standard,
        }
    }
}

/// Checks the card counts of a decklist from a client. The error is a message
/// for that client.
pub fn deck_entries(decklist: &[api::DecklistEntry]) -> Result<Vec<DeckEntry>, String> {
    checked_entries(decklist, MAX_DECK_CARDS, "a deck")
}

/// Checks the sideboard. The error is a message for that client.
pub fn sideboard_entries(sideboard: &[api::DecklistEntry]) -> Result<Vec<DeckEntry>, String> {
    checked_entries(sideboard, MAX_SIDEBOARD_CARDS, "a sideboard")
}

fn checked_entries(
    decklist: &[api::DecklistEntry],
    limit: u32,
    label: &str,
) -> Result<Vec<DeckEntry>, String> {
    let mut total: u32 = 0;
    let mut entries = Vec::with_capacity(decklist.len());

    for entry in decklist {
        let count = u32::try_from(entry.count)
            .map_err(|_| format!("count for {} must not be negative", entry.card_name))?;
        total = total
            .checked_add(count)
            .filter(|total| *total <= limit)
            .ok_or_else(|| format!("{label} can hold at most {limit} cards"))?;
        entries.push(DeckEntry {
            card_name: entry.card_name.clone(),
            count,
        });
    }

    Ok(entries)
}
