use mtg_server_sdk::model as api;

use crate::deck::loader::DeckEntry;
use crate::game::state::GameStatus;
use crate::store::GameListItem;

/// Guards the server against a decklist that asks for millions of card
/// objects. No supported format comes close to this many cards.
const MAX_DECK_CARDS: u32 = 1000;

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
    let mut total: u32 = 0;
    let mut entries = Vec::with_capacity(decklist.len());

    for entry in decklist {
        let count = u32::try_from(entry.count)
            .map_err(|_| format!("count for {} must not be negative", entry.card_name))?;
        total = total
            .checked_add(count)
            .filter(|total| *total <= MAX_DECK_CARDS)
            .ok_or_else(|| format!("a deck can hold at most {MAX_DECK_CARDS} cards"))?;
        entries.push(DeckEntry {
            card_name: entry.card_name.clone(),
            count,
        });
    }

    Ok(entries)
}
