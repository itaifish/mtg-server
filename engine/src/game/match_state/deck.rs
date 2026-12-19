use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::deck::format::Format;
use crate::deck::loader::DeckEntry;
use crate::deck::validation::validate_deck;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckCard {
    pub card_name: String,
    pub count: u32,
}

impl From<&DeckEntry> for DeckCard {
    fn from(entry: &DeckEntry) -> Self {
        Self {
            card_name: entry.card_name.clone(),
            count: entry.count,
        }
    }
}

impl From<&DeckCard> for DeckEntry {
    fn from(card: &DeckCard) -> Self {
        Self {
            card_name: card.card_name.clone(),
            count: card.count,
        }
    }
}

/// A main deck and the sideboard that goes with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchDeck {
    pub main: Vec<DeckCard>,
    pub sideboard: Vec<DeckCard>,
}

impl MatchDeck {
    pub fn from_entries(main: &[DeckEntry], sideboard: &[DeckEntry]) -> Self {
        Self {
            main: main.iter().map(DeckCard::from).collect(),
            sideboard: sideboard.iter().map(DeckCard::from).collect(),
        }
    }

    pub fn main_entries(&self) -> Vec<DeckEntry> {
        self.main.iter().map(DeckEntry::from).collect()
    }

    pub fn sideboard_entries(&self) -> Vec<DeckEntry> {
        self.sideboard.iter().map(DeckEntry::from).collect()
    }

    /// How many copies of each card the main deck and sideboard hold
    /// together.
    fn card_pool(&self) -> BTreeMap<&str, u32> {
        let mut pool = BTreeMap::new();
        for card in self.main.iter().chain(&self.sideboard) {
            let count = pool.entry(card.card_name.as_str()).or_insert(0u32);
            *count = count.saturating_add(card.count);
        }
        pool
    }

    /// Checks a deck for a later game of the match. Sideboarding only moves
    /// cards between the main deck and the sideboard, so both together must
    /// hold exactly the registered cards, and the result must still follow
    /// the rules of the format. The error is a message for the player.
    pub fn check_swap(&self, registered: &MatchDeck, format: Format) -> Result<(), String> {
        let pool = self.card_pool();
        let registered_pool = registered.card_pool();
        let names = pool.keys().chain(registered_pool.keys());
        for name in names {
            let count = pool.get(name).copied().unwrap_or(0);
            let expected = registered_pool.get(name).copied().unwrap_or(0);
            if count != expected {
                return Err(format!(
                    "{name}: the deck and sideboard must hold the {expected} registered copies, and they hold {count}"
                ));
            }
        }
        validate_deck(format, &self.main_entries(), &self.sideboard_entries())
            .map_err(|error| error.to_string())
    }
}
