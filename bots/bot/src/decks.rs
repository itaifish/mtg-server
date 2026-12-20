//! The contract deck id and list labels of a soak deck, and the experiment's
//! seat-cells.

use mtg_bots_contract::ids::{decklist_sha256, DeckId, Tables};
use mtg_bots_contract::labels::{ListHash, PrivilegedLabels};
use mtg_engine::cards::tests_decklists::PRESET_DECKS;
use mtg_engine::soak::{Deck, Matchup, DECK_NAMES};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("deck {0} has no row in deck_ids.csv")]
pub struct UnknownDeck(pub &'static str);

/// The row of the deck's current list, or the newest row of its slug when
/// the list changed after the table was cut. The environment's opponent
/// manifest picks rows the same way.
pub fn deck_id(deck: Deck) -> Result<DeckId, UnknownDeck> {
    let tables = Tables::embedded();
    let slug = deck.preset_id();
    PRESET_DECKS
        .iter()
        .find(|preset| preset.id == slug)
        .and_then(|preset| {
            tables
                .decks
                .id(slug, &decklist_sha256(&preset.main, &preset.sideboard))
        })
        .or_else(|| tables.decks.latest(slug))
        .ok_or(UnknownDeck(slug))
}

/// The SHA-256 of the deck's current preset list.
pub fn list_hash(deck: Deck) -> Result<ListHash, UnknownDeck> {
    let slug = deck.preset_id();
    let preset = PRESET_DECKS
        .iter()
        .find(|preset| preset.id == slug)
        .ok_or(UnknownDeck(slug))?;
    ListHash::from_hex(&decklist_sha256(&preset.main, &preset.sideboard))
        .map_err(|_| UnknownDeck(slug))
}

/// The privileged labels of a seat that plays `deck` against `opponent`.
pub fn labels(deck: Deck, opponent: Deck) -> Result<PrivilegedLabels, UnknownDeck> {
    Ok(PrivilegedLabels {
        list_sha256: list_hash(deck)?,
        opponent_list_sha256: list_hash(opponent)?,
        preset: Some(deck_id(deck)?),
        opponent_preset: Some(deck_id(opponent)?),
    })
}

const CELL_SEPARATOR: char = '/';

/// The pairing of Experiment 1.
pub const EXPERIMENT_DECKS: [Deck; 2] = [Deck::RubyStorm, Deck::EsperGoryos];

/// The four seat-cells of Experiment 1, the first deck on the play.
pub fn experiment_cells() -> Vec<Matchup> {
    EXPERIMENT_DECKS
        .iter()
        .flat_map(|first| {
            EXPERIMENT_DECKS.iter().map(|second| Matchup {
                first: *first,
                second: *second,
            })
        })
        .collect()
}

/// A deck by its short name (`storm`) or its preset id (`ruby-storm`).
pub fn deck_named(name: &str) -> Option<Deck> {
    DECK_NAMES
        .iter()
        .map(|(_, deck)| *deck)
        .find(|deck| deck.name() == name || deck.preset_id() == name)
}

/// A seat-cell written `<play deck>/<draw deck>`, such as
/// `ruby-storm/esper-goryos`.
pub fn parse_cell(text: &str) -> Option<Matchup> {
    let (first, second) = text.split_once(CELL_SEPARATOR)?;
    Some(Matchup {
        first: deck_named(first)?,
        second: deck_named(second)?,
    })
}

pub fn cell_label(cell: Matchup) -> String {
    format!(
        "{}{CELL_SEPARATOR}{}",
        cell.first.preset_id(),
        cell.second.preset_id()
    )
}
