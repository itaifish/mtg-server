//! The append-only card and deck id tables, `card_ids.csv` and `deck_ids.csv`.
//! Each table has a lock file with its row count and the SHA-256 of the CSV
//! file. A table that does not match its lock was edited by hand: rows may be
//! appended only through `bots/contract/scripts/update_ids.py`.

use std::collections::HashMap;

use csv::ReaderBuilder;
use sha2::{Digest, Sha256};

use crate::constants::MAX_DECKS;
use crate::error::ContractError;

const CARD_IDS_CSV: &str = include_str!("../../card_ids.csv");
const CARD_IDS_LOCK: &str = include_str!("../../card_ids.lock");
const DECK_IDS_CSV: &str = include_str!("../../deck_ids.csv");
const DECK_IDS_LOCK: &str = include_str!("../../deck_ids.lock");

const LOCK_ROWS_KEY: &str = "rows";
const LOCK_SHA_KEY: &str = "sha256";

/// A row of `card_ids.csv`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CardId(pub u32);

impl CardId {
    pub const PAD: Self = Self(0);
    pub const UNKNOWN: Self = Self(1);
    pub const RESERVED_NAMES: [&'static str; 2] = ["<pad>", "<unknown>"];
}

/// A row of `deck_ids.csv`. The id is also the deck's slot in the global
/// token's `posterior`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeckId(pub u16);

/// The parsed lock file of one table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lock {
    pub rows: usize,
    pub sha256: String,
}

impl Lock {
    pub fn parse(text: &str) -> Result<Self, ContractError> {
        let fields: HashMap<&str, &str> = text
            .lines()
            .filter_map(|line| line.split_once(' '))
            .collect();
        let field = |key: &'static str| {
            fields
                .get(key)
                .copied()
                .ok_or(ContractError::LockField(key))
        };
        let rows = field(LOCK_ROWS_KEY)?
            .parse()
            .map_err(|_| ContractError::LockField(LOCK_ROWS_KEY))?;
        Ok(Self {
            rows,
            sha256: field(LOCK_SHA_KEY)?.to_owned(),
        })
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The names of one id table in id order.
#[derive(Debug, Clone)]
pub struct IdTable {
    names: Vec<String>,
    ids: HashMap<String, u32>,
}

impl IdTable {
    /// Parses a table and checks it against its lock. The reader takes the
    /// columns by position, because the second column is `name` for cards
    /// and `slug` for decks.
    pub fn parse(
        file: &'static str,
        csv_text: &str,
        lock_text: &str,
    ) -> Result<Self, ContractError> {
        let lock = Lock::parse(lock_text)?;
        let mut reader = ReaderBuilder::new()
            .has_headers(true)
            .from_reader(csv_text.as_bytes());
        let mut names = Vec::new();
        for (position, record) in reader.deserialize::<(u32, String)>().enumerate() {
            let (id, name) = record.map_err(|source| ContractError::Csv {
                file,
                message: source.to_string(),
            })?;
            if usize::try_from(id).ok() != Some(position) {
                return Err(ContractError::IdOutOfOrder { file, id, position });
            }
            names.push(name);
        }
        if names.len() != lock.rows || sha256_hex(csv_text.as_bytes()) != lock.sha256 {
            return Err(ContractError::LockMismatch { file });
        }
        let ids = names
            .iter()
            .zip(0..)
            .map(|(name, id)| (name.clone(), id))
            .collect();
        Ok(Self { names, ids })
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    pub fn id(&self, name: &str) -> Option<u32> {
        self.ids.get(name).copied()
    }

    pub fn name(&self, id: u32) -> Option<&str> {
        self.names
            .get(usize::try_from(id).ok()?)
            .map(String::as_str)
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }
}

/// `card_ids.csv`.
#[derive(Debug, Clone)]
pub struct CardTable(IdTable);

impl CardTable {
    pub const FILE: &'static str = "card_ids.csv";

    pub fn parse(csv_text: &str, lock_text: &str) -> Result<Self, ContractError> {
        let table = IdTable::parse(Self::FILE, csv_text, lock_text)?;
        let reserved = CardId::RESERVED_NAMES
            .iter()
            .zip([CardId::PAD, CardId::UNKNOWN]);
        for (name, id) in reserved {
            if table.name(id.0) != Some(*name) {
                return Err(ContractError::ReservedRow {
                    file: Self::FILE,
                    id: id.0,
                    name,
                });
            }
        }
        Ok(Self(table))
    }

    /// The table compiled into this crate.
    pub fn embedded() -> Result<Self, ContractError> {
        Self::parse(CARD_IDS_CSV, CARD_IDS_LOCK)
    }

    pub fn id(&self, name: &str) -> Option<CardId> {
        self.0.id(name).map(CardId)
    }

    pub fn name(&self, id: CardId) -> Option<&str> {
        self.0.name(id.0)
    }

    pub fn table(&self) -> &IdTable {
        &self.0
    }
}

/// `deck_ids.csv`, keyed by the deck's id in `presetDecks.json`.
#[derive(Debug, Clone)]
pub struct DeckTable(IdTable);

impl DeckTable {
    pub const FILE: &'static str = "deck_ids.csv";

    pub fn parse(csv_text: &str, lock_text: &str) -> Result<Self, ContractError> {
        let table = IdTable::parse(Self::FILE, csv_text, lock_text)?;
        if table.len() > MAX_DECKS {
            return Err(ContractError::TooManyDecks { decks: table.len() });
        }
        Ok(Self(table))
    }

    /// The table compiled into this crate.
    pub fn embedded() -> Result<Self, ContractError> {
        Self::parse(DECK_IDS_CSV, DECK_IDS_LOCK)
    }

    pub fn id(&self, slug: &str) -> Option<DeckId> {
        self.0
            .id(slug)
            .and_then(|id| u16::try_from(id).ok())
            .map(DeckId)
    }

    pub fn slug(&self, id: DeckId) -> Option<&str> {
        self.0.name(u32::from(id.0))
    }

    pub fn table(&self) -> &IdTable {
        &self.0
    }
}
