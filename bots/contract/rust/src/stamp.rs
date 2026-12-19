//! The compatibility stamp: the schema and encoder versions plus the id
//! tables a shard, a checkpoint or an inference request was built with.
//! Shards carry it as Arrow schema metadata, ONNX checkpoints as
//! `metadata_props`, and `ActRequest` observation streams as Arrow schema
//! metadata. The same keys are used everywhere.

use crate::constants::{stamp_key, ENCODER_VERSION, SCHEMA_VERSION};
use crate::error::ContractError;
use crate::ids::{TableStamp, Tables};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub schema_version: u32,
    pub encoder_version: u32,
    pub card_table: TableStamp,
    pub deck_table: TableStamp,
}

impl Stamp {
    /// The stamp of this crate and the tables compiled into it.
    pub fn local() -> Self {
        let tables = Tables::embedded();
        Self {
            schema_version: SCHEMA_VERSION,
            encoder_version: ENCODER_VERSION,
            card_table: tables.cards.table().stamp(),
            deck_table: tables.decks.table().stamp(),
        }
    }

    /// The stamp as key and value pairs, in `schema.json` order.
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            (stamp_key::SCHEMA_VERSION, self.schema_version.to_string()),
            (stamp_key::ENCODER_VERSION, self.encoder_version.to_string()),
            (stamp_key::CARD_TABLE_ROWS, self.card_table.rows.to_string()),
            (stamp_key::CARD_TABLE_SHA256, self.card_table.sha256.clone()),
            (stamp_key::DECK_TABLE_ROWS, self.deck_table.rows.to_string()),
            (stamp_key::DECK_TABLE_SHA256, self.deck_table.sha256.clone()),
        ]
    }

    /// Reads a stamp through a key lookup, so Arrow metadata and ONNX
    /// `metadata_props` share one parser.
    pub fn read<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Result<Self, ContractError> {
        let text = |key: &'static str| get(key).ok_or(ContractError::MissingMetadata(key));
        let number = |key: &'static str| -> Result<usize, ContractError> {
            let value = text(key)?;
            value.parse().map_err(|_| ContractError::BadMetadata {
                key,
                value: value.to_owned(),
            })
        };
        let version = |key: &'static str| -> Result<u32, ContractError> {
            u32::try_from(number(key)?).map_err(|_| ContractError::BadMetadata {
                key,
                value: text(key).unwrap_or_default().to_owned(),
            })
        };
        Ok(Self {
            schema_version: version(stamp_key::SCHEMA_VERSION)?,
            encoder_version: version(stamp_key::ENCODER_VERSION)?,
            card_table: TableStamp {
                rows: number(stamp_key::CARD_TABLE_ROWS)?,
                sha256: text(stamp_key::CARD_TABLE_SHA256)?.to_owned(),
            },
            deck_table: TableStamp {
                rows: number(stamp_key::DECK_TABLE_ROWS)?,
                sha256: text(stamp_key::DECK_TABLE_SHA256)?.to_owned(),
            },
        })
    }

    /// Accepts a stamp with this crate's schema and encoder versions whose
    /// id tables are the compiled tables or a prefix of them. A table with
    /// more rows than the compiled one is rejected: the reader must be
    /// rebuilt with the newer contract.
    pub fn check(&self, tables: &Tables) -> Result<(), ContractError> {
        let versions = [
            (
                stamp_key::SCHEMA_VERSION,
                SCHEMA_VERSION,
                self.schema_version,
            ),
            (
                stamp_key::ENCODER_VERSION,
                ENCODER_VERSION,
                self.encoder_version,
            ),
        ];
        for (key, expected, found) in versions {
            if expected != found {
                return Err(ContractError::VersionMismatch {
                    key,
                    expected: expected.to_string(),
                    found: found.to_string(),
                });
            }
        }
        tables.cards.table().check(&self.card_table)?;
        tables.decks.table().check(&self.deck_table)
    }
}
