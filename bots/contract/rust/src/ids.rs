//! The append-only card and deck id tables, `card_ids.csv` and `deck_ids.csv`.
//! `card_features.csv` follows the same lock and prefix rules, in
//! `features.rs`.
//! Each table has a lock file with its row count and the SHA-256 of the CSV
//! file. A table that does not match its lock was edited by hand: rows may be
//! appended only through `bots/contract/scripts/update_ids.py`.
//!
//! `card_ids.csv` names three kinds of row: a card by its printed name, a
//! token as `token:<name>`, and a creature type as `creature_type:<name>`.
//! `deck_ids.csv` keys a deck by its preset slug and the SHA-256 of its
//! decklist, so an edited list gets a new id.

use std::collections::HashMap;
use std::sync::LazyLock;

use csv::ReaderBuilder;
use sha2::{Digest, Sha256};

use crate::constants::{CARD_CAPACITY, DECK_TABLE_CAPACITY};
use crate::error::ContractError;
use crate::features::FeatureTable;
use crate::parts::PartTable;
use crate::prefix_hash::PrefixHashes;

const CARD_IDS_CSV: &str = include_str!("../../card_ids.csv");
const CARD_IDS_LOCK: &str = include_str!("../../card_ids.lock");
const DECK_IDS_CSV: &str = include_str!("../../deck_ids.csv");
const DECK_IDS_LOCK: &str = include_str!("../../deck_ids.lock");

const LOCK_ROWS_KEY: &str = "rows";
const LOCK_SHA_KEY: &str = "sha256";
pub(crate) const LINE_END: char = '\n';
const MAIN_SECTION: &str = "main";
const SIDEBOARD_SECTION: &str = "sideboard";

pub const TOKEN_PREFIX: &str = "token:";
pub const CREATURE_TYPE_PREFIX: &str = "creature_type:";

/// A row of `card_ids.csv`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CardId(pub u32);

impl CardId {
    pub const PAD: Self = Self(0);
    pub const UNKNOWN: Self = Self(1);
    pub const RESERVED_NAMES: [&'static str; 2] = ["<pad>", "<unknown>"];
}

/// A row of `deck_ids.csv`: a preset list, an evaluation label that no model
/// input reads.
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

    /// The lock file text.
    pub fn render(&self) -> String {
        format!(
            "{LOCK_ROWS_KEY} {}{LINE_END}{LOCK_SHA_KEY} {}{LINE_END}",
            self.rows, self.sha256
        )
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// The SHA-256 of a decklist: one line per entry, `main` entries then
/// `sideboard` entries, each section sorted by name, as
/// `<section>\t<count>\t<name>\n`.
pub fn decklist_sha256(main: &[(&str, u32)], sideboard: &[(&str, u32)]) -> String {
    let mut text = String::new();
    for (section, entries) in [(MAIN_SECTION, main), (SIDEBOARD_SECTION, sideboard)] {
        let mut sorted = entries.to_vec();
        sorted.sort_unstable();
        for (name, count) in sorted {
            text.push_str(&format!("{section}\t{count}\t{name}{LINE_END}"));
        }
    }
    sha256_hex(text.as_bytes())
}

/// The row count and hash of a table's first rows, which is how shards,
/// checkpoints and requests name the table they were built with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableStamp {
    pub rows: usize,
    pub sha256: String,
}

/// The rows of one id table in id order, with the CSV text they came from.
#[derive(Debug, Clone)]
pub struct IdTable {
    file: &'static str,
    text: PrefixHashes,
    rows: Vec<Vec<String>>,
    ids: HashMap<String, u32>,
}

impl IdTable {
    /// Parses a table and checks it against its lock. The first column is
    /// the id and must equal the row number. The second column is the key.
    pub fn parse(
        file: &'static str,
        csv_text: &str,
        lock_text: &str,
    ) -> Result<Self, ContractError> {
        let lock = Lock::parse(lock_text)?;
        let mut reader = ReaderBuilder::new()
            .has_headers(true)
            .from_reader(csv_text.as_bytes());
        let mut rows = Vec::new();
        for (position, record) in reader.records().enumerate() {
            let record = record.map_err(|source| ContractError::Csv {
                file,
                message: source.to_string(),
            })?;
            let fields: Vec<String> = record.iter().map(str::to_owned).collect();
            let id: u32 = fields
                .first()
                .and_then(|id| id.parse().ok())
                .ok_or_else(|| ContractError::Csv {
                    file,
                    message: format!("row {position} has no numeric id"),
                })?;
            if usize::try_from(id).ok() != Some(position) {
                return Err(ContractError::IdOutOfOrder { file, id, position });
            }
            if fields.len() < 2 {
                return Err(ContractError::Csv {
                    file,
                    message: format!("row {position} has no key"),
                });
            }
            rows.push(fields);
        }
        if rows.len() != lock.rows || sha256_hex(csv_text.as_bytes()) != lock.sha256 {
            return Err(ContractError::LockMismatch { file });
        }
        let ids = rows
            .iter()
            .zip(0..)
            .map(|(row, id)| (row[1..].join("\t"), id))
            .collect();
        Ok(Self {
            file,
            text: PrefixHashes::new(csv_text, lock.rows, &lock.sha256),
            rows,
            ids,
        })
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    fn row(&self, id: u32) -> Option<&[String]> {
        self.rows.get(usize::try_from(id).ok()?).map(Vec::as_slice)
    }

    /// The stamp of the first `rows` rows: the SHA-256 of the header line and
    /// those rows exactly as the CSV file holds them.
    pub fn prefix_stamp(&self, rows: usize) -> Result<TableStamp, ContractError> {
        if rows > self.rows.len() {
            return Err(ContractError::NewerTable {
                file: self.file,
                rows,
                local: self.rows.len(),
            });
        }
        Ok(TableStamp {
            rows,
            sha256: self.text.sha256(rows),
        })
    }

    pub fn stamp(&self) -> TableStamp {
        self.prefix_stamp(self.rows.len())
            .expect("a table's full prefix exists")
    }

    /// Accepts a stamp from a table that is this table or a prefix of it.
    pub fn check(&self, remote: &TableStamp) -> Result<(), ContractError> {
        if self.prefix_stamp(remote.rows)? == *remote {
            Ok(())
        } else {
            Err(ContractError::TableMismatch { file: self.file })
        }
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
            if table.row(id.0).map(|row| row[1].as_str()) != Some(*name) {
                return Err(ContractError::ReservedRow {
                    file: Self::FILE,
                    id: id.0,
                    name,
                });
            }
        }
        if table.len() > CARD_CAPACITY {
            return Err(ContractError::TableFull {
                file: Self::FILE,
                rows: table.len(),
                capacity: CARD_CAPACITY,
            });
        }
        Ok(Self(table))
    }

    /// The table compiled into this crate.
    pub fn embedded() -> Result<Self, ContractError> {
        Self::parse(CARD_IDS_CSV, CARD_IDS_LOCK)
    }

    pub fn id(&self, name: &str) -> Option<CardId> {
        self.0.ids.get(name).copied().map(CardId)
    }

    pub fn token(&self, name: &str) -> Option<CardId> {
        self.id(&format!("{TOKEN_PREFIX}{name}"))
    }

    pub fn creature_type(&self, name: &str) -> Option<CardId> {
        self.id(&format!("{CREATURE_TYPE_PREFIX}{name}"))
    }

    pub fn name(&self, id: CardId) -> Option<&str> {
        self.0.row(id.0).map(|row| row[1].as_str())
    }

    pub fn table(&self) -> &IdTable {
        &self.0
    }
}

/// `deck_ids.csv`: id, preset slug and decklist SHA-256.
#[derive(Debug, Clone)]
pub struct DeckTable(IdTable);

impl DeckTable {
    pub const FILE: &'static str = "deck_ids.csv";
    const KEY_COLUMNS: usize = 3;

    pub fn parse(csv_text: &str, lock_text: &str) -> Result<Self, ContractError> {
        let table = IdTable::parse(Self::FILE, csv_text, lock_text)?;
        if let Some(position) = table
            .rows
            .iter()
            .position(|row| row.len() != Self::KEY_COLUMNS)
        {
            return Err(ContractError::Csv {
                file: Self::FILE,
                message: format!("row {position} needs id, slug and list_sha256"),
            });
        }
        if table.len() > DECK_TABLE_CAPACITY {
            return Err(ContractError::TableFull {
                file: Self::FILE,
                rows: table.len(),
                capacity: DECK_TABLE_CAPACITY,
            });
        }
        Ok(Self(table))
    }

    /// The table compiled into this crate.
    pub fn embedded() -> Result<Self, ContractError> {
        Self::parse(DECK_IDS_CSV, DECK_IDS_LOCK)
    }

    /// The id of one exact decklist.
    pub fn id(&self, slug: &str, list_sha256: &str) -> Option<DeckId> {
        self.0
            .ids
            .get(&format!("{slug}\t{list_sha256}"))
            .and_then(|id| u16::try_from(*id).ok())
            .map(DeckId)
    }

    /// The newest id of a slug, for code that names a deck without its list.
    pub fn latest(&self, slug: &str) -> Option<DeckId> {
        let position = self.0.rows.iter().rposition(|row| row[1] == slug)?;
        u16::try_from(position).ok().map(DeckId)
    }

    pub fn slug(&self, id: DeckId) -> Option<&str> {
        self.0.row(u32::from(id.0)).map(|row| row[1].as_str())
    }

    pub fn table(&self) -> &IdTable {
        &self.0
    }
}

/// The tables compiled into this crate.
#[derive(Debug, Clone)]
pub struct Tables {
    pub cards: CardTable,
    pub decks: DeckTable,
    pub features: FeatureTable,
    pub parts: PartTable,
}

static EMBEDDED: LazyLock<Tables> = LazyLock::new(|| Tables {
    cards: CardTable::embedded()
        .expect("card_ids.csv matches its lock; tests/contract/ids_test.rs checks it"),
    decks: DeckTable::embedded()
        .expect("deck_ids.csv matches its lock; tests/contract/ids_test.rs checks it"),
    features: FeatureTable::embedded()
        .expect("card_features.csv matches its lock; tests/contract/features_test.rs checks it"),
    parts: PartTable::embedded()
        .expect("card_parts.csv matches its lock; tests/contract/parts_test.rs checks it"),
});

impl Tables {
    pub fn embedded() -> &'static Self {
        &EMBEDDED
    }
}
