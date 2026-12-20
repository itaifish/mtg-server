//! The facts every episode of one shard shares, stored as the shard's Arrow
//! schema metadata together with the compatibility stamp. The deck table
//! stamp names the table the shard's preset labels index. It is not part of
//! the model stamp, because no model input reads a preset.

use arrow_schema::Metadata;

use crate::constants::metadata_key;
use crate::episode::Steps;
use crate::error::ContractError;
use crate::ids::{TableStamp, Tables};
use crate::stamp::Stamp;
use crate::vocab::{Mode, Vocabulary};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardMetadata {
    pub engine_commit: String,
    pub macro_version: u32,
    pub run_id: String,
    pub actor_id: String,
    pub mode: Mode,
}

/// The local stamp as Arrow metadata.
pub fn stamp_metadata(stamp: &Stamp) -> Metadata {
    stamp.pairs().into_iter().collect()
}

/// Reads the stamp from Arrow metadata and checks it against `tables`.
pub fn check_stamp(map: &Metadata, tables: &Tables) -> Result<Stamp, ContractError> {
    let stamp = Stamp::read(|key| map.get(key).map(String::as_str))?;
    stamp.check(tables)?;
    Ok(stamp)
}

impl ShardMetadata {
    /// The schema metadata: this crate's stamp and the shard facts.
    pub fn to_map(&self) -> Metadata {
        let mut map = stamp_metadata(&Stamp::local());
        let facts = [
            (metadata_key::ENGINE_COMMIT, self.engine_commit.clone()),
            (metadata_key::MACRO_VERSION, self.macro_version.to_string()),
            (metadata_key::RUN_ID, self.run_id.clone()),
            (metadata_key::ACTOR_ID, self.actor_id.clone()),
            (metadata_key::MODE, self.mode.name().to_owned()),
        ];
        let decks = Tables::embedded().decks.table().stamp();
        map.insert(
            metadata_key::DECK_TABLE_ROWS.to_owned(),
            decks.rows.to_string(),
        );
        map.insert(metadata_key::DECK_TABLE_SHA256.to_owned(), decks.sha256);
        for (key, value) in facts {
            map.insert(key, value);
        }
        map
    }

    /// Reads schema metadata, and rejects a shard whose stamp `tables` does
    /// not accept.
    pub fn from_map(map: &Metadata, tables: &Tables) -> Result<Self, ContractError> {
        check_stamp(map, tables)?;
        let get = |key: &'static str| map.get(key).ok_or(ContractError::MissingMetadata(key));
        let deck_rows = get(metadata_key::DECK_TABLE_ROWS)?;
        tables.decks.table().check(&TableStamp {
            rows: deck_rows.parse().map_err(|_| ContractError::BadMetadata {
                key: metadata_key::DECK_TABLE_ROWS,
                value: deck_rows.clone(),
            })?,
            sha256: get(metadata_key::DECK_TABLE_SHA256)?.clone(),
        })?;
        let macro_version = get(metadata_key::MACRO_VERSION)?;
        Ok(Self {
            engine_commit: get(metadata_key::ENGINE_COMMIT)?.clone(),
            macro_version: macro_version
                .parse()
                .map_err(|_| ContractError::BadMetadata {
                    key: metadata_key::MACRO_VERSION,
                    value: macro_version.clone(),
                })?,
            run_id: get(metadata_key::RUN_ID)?.clone(),
            actor_id: get(metadata_key::ACTOR_ID)?.clone(),
            mode: Mode::from_name(get(metadata_key::MODE)?)?,
        })
    }
}

impl Mode {
    /// Behavior-cloning shards hold purposeful-bot episodes only, and the
    /// other modes hold checkpoint episodes only.
    pub fn accepts(self, steps: &Steps) -> bool {
        matches!(
            (self, steps),
            (Mode::BehaviorCloning, Steps::Cloned(_))
                | (Mode::SelfPlay | Mode::Probe, Steps::Policy { .. })
        )
    }
}
