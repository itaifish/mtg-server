//! The facts every episode of one shard shares, stored as the shard's Arrow
//! schema metadata together with the compatibility stamp.

use arrow_schema::Metadata;

use crate::constants::metadata_key;
use crate::episode::Steps;
use crate::error::ContractError;
use crate::ids::Tables;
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
