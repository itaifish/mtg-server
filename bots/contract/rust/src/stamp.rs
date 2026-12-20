//! The compatibility stamp: the schema, encoder and feature versions plus the
//! card table, the card feature table and the card part table a shard, a
//! checkpoint or an inference request was built with.
//! Shards carry it as Arrow schema metadata, ONNX checkpoints as
//! `metadata_props`, and `ActRequest` observation streams as Arrow schema
//! metadata. The same keys are used everywhere.

use crate::constants::{stamp_key, ENCODER_VERSION, FEATURES_VERSION, SCHEMA_VERSION};
use crate::error::ContractError;
use crate::ids::{TableStamp, Tables};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub schema_version: u32,
    pub encoder_version: u32,
    pub features_version: u32,
    pub card_table: TableStamp,
    pub card_features: TableStamp,
    pub card_parts: TableStamp,
}

impl Stamp {
    /// The stamp of this crate and the tables compiled into it.
    pub fn local() -> Self {
        let tables = Tables::embedded();
        Self {
            schema_version: SCHEMA_VERSION,
            encoder_version: ENCODER_VERSION,
            features_version: FEATURES_VERSION,
            card_table: tables.cards.table().stamp(),
            card_features: tables.features.stamp(),
            card_parts: tables.parts.stamp(),
        }
    }

    /// The stamp as key and value pairs, in `schema.json` order.
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            (stamp_key::SCHEMA_VERSION, self.schema_version.to_string()),
            (stamp_key::ENCODER_VERSION, self.encoder_version.to_string()),
            (
                stamp_key::FEATURES_VERSION,
                self.features_version.to_string(),
            ),
            (stamp_key::CARD_TABLE_ROWS, self.card_table.rows.to_string()),
            (stamp_key::CARD_TABLE_SHA256, self.card_table.sha256.clone()),
            (
                stamp_key::CARD_FEATURES_ROWS,
                self.card_features.rows.to_string(),
            ),
            (
                stamp_key::CARD_FEATURES_SHA256,
                self.card_features.sha256.clone(),
            ),
            (stamp_key::CARD_PARTS_ROWS, self.card_parts.rows.to_string()),
            (stamp_key::CARD_PARTS_SHA256, self.card_parts.sha256.clone()),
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
            features_version: version(stamp_key::FEATURES_VERSION)?,
            card_table: TableStamp {
                rows: number(stamp_key::CARD_TABLE_ROWS)?,
                sha256: text(stamp_key::CARD_TABLE_SHA256)?.to_owned(),
            },
            card_features: TableStamp {
                rows: number(stamp_key::CARD_FEATURES_ROWS)?,
                sha256: text(stamp_key::CARD_FEATURES_SHA256)?.to_owned(),
            },
            card_parts: TableStamp {
                rows: number(stamp_key::CARD_PARTS_ROWS)?,
                sha256: text(stamp_key::CARD_PARTS_SHA256)?.to_owned(),
            },
        })
    }

    /// Accepts a stamp with this crate's schema and encoder versions whose
    /// tables are the compiled tables or a prefix of them. A table with
    /// more rows than the compiled one is rejected: the reader must be
    /// rebuilt with the newer contract. The feature and part tables are
    /// checked only under this crate's `features_version`: a checkpoint holds
    /// the rows it trained with, so rows from another features version are
    /// the checkpoint's to keep.
    pub fn check(&self, tables: &Tables) -> Result<(), ContractError> {
        self.check_versions(SCHEMA_VERSION, ENCODER_VERSION)?;
        tables.cards.table().check(&self.card_table)?;
        if self.features_version == FEATURES_VERSION {
            tables.features.check(&self.card_features)?;
            tables.parts.check(&self.card_parts)?;
        }
        Ok(())
    }

    /// Accepts a request for this checkpoint stamp when both have the same
    /// schema and encoder versions, the checkpoint's card table is a prefix
    /// of the request's, and both part tables are prefixes of this crate's.
    /// The checkpoint's network holds the feature and part rows it trained
    /// with, so the request's feature table and `features_version` do not
    /// matter. A request names parts by row, so a part table from another
    /// features version, whose rows may be in another order, does not serve.
    /// Card ids and part rows past the checkpoint's rows read as `<unknown>`
    /// in the network.
    pub fn serves(&self, request: &Stamp, tables: &Tables) -> Result<(), ContractError> {
        request.check_versions(self.schema_version, self.encoder_version)?;
        let cards = tables.cards.table();
        cards.check(&self.card_table)?;
        cards.check(&request.card_table)?;
        if self.card_table.rows > request.card_table.rows {
            return Err(ContractError::RequestTableOlder {
                checkpoint: self.card_table.rows,
                request: request.card_table.rows,
            });
        }
        tables.parts.check(&self.card_parts)?;
        tables.parts.check(&request.card_parts)?;
        Ok(())
    }

    fn check_versions(&self, schema: u32, encoder: u32) -> Result<(), ContractError> {
        let versions = [
            (stamp_key::SCHEMA_VERSION, schema, self.schema_version),
            (stamp_key::ENCODER_VERSION, encoder, self.encoder_version),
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
        Ok(())
    }
}
