//! A lobby from two explicit decklists, for the bots, which play any legal
//! list rather than only the frozen presets.

use thiserror::Error;

use super::matchup::{lobby_state, Lobby, SEATS};
use crate::deck::bot_list::{validate_bot_deck, BotListError};
use crate::deck::format::Format;
use crate::deck::loader::{load_deck, load_sideboard, DeckEntry};
use crate::deck::validation::DeckError;

/// The format every explicit list is checked against. The preset lists are
/// Modern lists.
pub const LIST_FORMAT: Format = Format::Modern;

/// One seat's decklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatList {
    pub main: Vec<DeckEntry>,
    pub sideboard: Vec<DeckEntry>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ListLobbyError {
    #[error("the list for {seat} is not a legal deck: {source}")]
    Illegal {
        seat: &'static str,
        #[source]
        source: DeckError,
    },
    #[error("the list for {seat} has {entries} distinct cards, main deck and sideboard counted apart, and a bot reads at most {max}")]
    TooWide {
        seat: &'static str,
        entries: usize,
        max: usize,
    },
}

impl ListLobbyError {
    /// The position in the lobby of the list that failed: 0 for the first.
    pub fn position(&self) -> usize {
        let seat = match self {
            Self::Illegal { seat, .. } | Self::TooWide { seat, .. } => seat,
        };
        SEATS
            .iter()
            .position(|known| known == seat)
            .unwrap_or_default()
    }
}

/// A lobby with each seat's list loaded through the deck loader, as
/// `new_lobby` loads a preset in the classic style. Both lists are checked
/// with `validate_bot_deck` first, so an illegal or too wide list never
/// starts a game. The game RNG starts from `seed`.
pub fn new_lobby_with_lists(lists: [&SeatList; 2], seed: u64) -> Result<Lobby, ListLobbyError> {
    for (seat, list) in SEATS.into_iter().zip(lists) {
        validate_bot_deck(LIST_FORMAT, &list.main, &list.sideboard).map_err(
            |error| match error {
                BotListError::Illegal(source) => ListLobbyError::Illegal { seat, source },
                BotListError::TooWide { entries, max } => {
                    ListLobbyError::TooWide { seat, entries, max }
                }
            },
        )?;
    }
    let mut state = lobby_state(seed);
    for (seat, list) in SEATS.into_iter().zip(lists) {
        load_deck(&mut state, seat, &list.main).expect("a validated main deck loads");
        load_sideboard(&mut state, seat, &list.sideboard).expect("a validated sideboard loads");
    }
    Ok(Lobby {
        state,
        lines: vec![],
    })
}
