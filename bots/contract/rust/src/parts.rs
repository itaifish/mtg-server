//! `card_parts.csv`: the feature vector of every distinct mode and activated
//! ability the registry's cards have, keyed by `features::part_key`. A `mode`
//! or `activate_ability` candidate names its row in `cand_part`, so the
//! model reads what the chosen part does, and a card it has not trained on
//! shares the row of any trained card with the same ability.
//!
//! The table follows `card_features.csv`: its lock carries the
//! `features_version` its rows were computed for, it only grows within one
//! version, and the learner keeps the rows it trained with.

use std::collections::HashMap;

use crate::constants::{FEATURES_VERSION, F_CARD};
use crate::error::ContractError;
use crate::features::{self, CardFeatures, FeatureLock};
use crate::ids::{sha256_hex, TableStamp, LINE_END};
use crate::prefix_hash::PrefixHashes;

const PARTS_CSV: &str = include_str!("../../card_parts.csv");
const PARTS_LOCK: &str = include_str!("../../card_parts.lock");

const ID_COLUMN: &str = "id";
const KEY_COLUMN: &str = "key";
const FIELD_SEPARATOR: char = ',';

/// A row of `card_parts.csv`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct PartId(pub u32);

impl PartId {
    /// A candidate that picks no mode or ability.
    pub const NONE: Self = Self(0);
    /// A mode or ability the table does not hold, such as one an effect
    /// grants that no registry card prints.
    pub const UNKNOWN: Self = Self(1);
    pub const RESERVED_KEYS: [&'static str; 2] = ["<none>", "<unknown>"];
}

/// The CSV header: `id`, `key`, then the feature columns of
/// `card_features.csv`.
pub fn header() -> String {
    let features = features::header();
    let columns = features
        .split_once(FIELD_SEPARATOR)
        .map_or("", |(_, columns)| columns);
    format!("{ID_COLUMN}{FIELD_SEPARATOR}{KEY_COLUMN}{FIELD_SEPARATOR}{columns}")
}

/// The whole table: the two reserved rows, then `parts` in order.
pub fn render(parts: &[(String, CardFeatures)]) -> String {
    let empty = CardFeatures::from_values([0; F_CARD]);
    let reserved = PartId::RESERVED_KEYS
        .iter()
        .map(|key| ((*key).to_owned(), empty.clone()));
    let mut text = header();
    text.push(LINE_END);
    for (id, (key, row)) in reserved.chain(parts.iter().cloned()).enumerate() {
        text.push_str(&format!("{id}{FIELD_SEPARATOR}{key}"));
        for value in row.values() {
            text.push(FIELD_SEPARATOR);
            text.push_str(&value.to_string());
        }
        text.push(LINE_END);
    }
    text
}

#[derive(Debug, Clone)]
pub struct PartTable {
    text: PrefixHashes,
    rows: Vec<CardFeatures>,
    ids: HashMap<String, PartId>,
}

impl PartTable {
    pub const FILE: &'static str = "card_parts.csv";

    pub fn parse(csv_text: &str, lock_text: &str) -> Result<Self, ContractError> {
        let lock = FeatureLock::parse(lock_text)?;
        if lock.features_version != FEATURES_VERSION {
            return Err(ContractError::FeatureTableVersion {
                table: lock.features_version,
                contract: FEATURES_VERSION,
            });
        }
        let bad = |message: String| ContractError::Csv {
            file: Self::FILE,
            message,
        };
        let mut lines = csv_text.lines();
        if lines.next() != Some(header().as_str()) {
            return Err(bad("the header does not match card_features.csv".to_owned()));
        }
        let mut rows = Vec::new();
        let mut ids = HashMap::new();
        for (position, line) in lines.enumerate() {
            let mut fields = line.split(FIELD_SEPARATOR);
            let id: Option<usize> = fields.next().and_then(|id| id.parse().ok());
            if id != Some(position) {
                return Err(bad(format!("row {position} does not start with its id")));
            }
            let key = fields
                .next()
                .ok_or_else(|| bad(format!("row {position} has no key")))?;
            let values: Vec<i64> = fields
                .map(str::parse)
                .collect::<Result<_, _>>()
                .map_err(|_| bad(format!("row {position} has a value that is not an integer")))?;
            let values: [i64; F_CARD] = values
                .try_into()
                .map_err(|_| bad(format!("row {position} does not have F_CARD values")))?;
            let part = PartId(
                u32::try_from(position).map_err(|_| bad(format!("row {position} is too far")))?,
            );
            if ids.insert(key.to_owned(), part).is_some() {
                return Err(bad(format!("row {position} repeats key {key}")));
            }
            rows.push(CardFeatures::from_values(values));
        }
        for (position, key) in PartId::RESERVED_KEYS.iter().enumerate() {
            if ids.get(*key).and_then(|id| usize::try_from(id.0).ok()) != Some(position) {
                return Err(bad(format!("row {position} is not {key}")));
            }
        }
        if rows.len() != lock.lock.rows || sha256_hex(csv_text.as_bytes()) != lock.lock.sha256 {
            return Err(ContractError::LockMismatch { file: Self::FILE });
        }
        Ok(Self {
            text: PrefixHashes::new(csv_text, lock.lock.rows, &lock.lock.sha256),
            rows,
            ids,
        })
    }

    /// The table compiled into this crate.
    pub fn embedded() -> Result<Self, ContractError> {
        Self::parse(PARTS_CSV, PARTS_LOCK)
    }

    /// The row of the part with `key`, or `UNKNOWN`.
    pub fn id(&self, key: &str) -> PartId {
        self.ids.get(key).copied().unwrap_or(PartId::UNKNOWN)
    }

    pub fn rows(&self) -> &[CardFeatures] {
        &self.rows
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn text(&self) -> &str {
        self.text.text()
    }

    pub fn prefix_stamp(&self, rows: usize) -> Result<TableStamp, ContractError> {
        if rows > self.rows.len() {
            return Err(ContractError::NewerTable {
                file: Self::FILE,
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
            Err(ContractError::TableMismatch { file: Self::FILE })
        }
    }
}
