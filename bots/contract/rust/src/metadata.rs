//! The facts every episode of one shard shares, stored as the shard's Arrow
//! schema metadata.

use arrow_schema::Metadata;

use crate::constants::{metadata_key, ENCODER_VERSION, SCHEMA_VERSION};
use crate::episode::Steps;
use crate::error::ContractError;
use crate::vocab::{Mode, Vocabulary};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardMetadata {
    pub engine_commit: String,
    pub macro_version: u32,
    pub run_id: String,
    pub actor_id: String,
    pub mode: Mode,
}

impl ShardMetadata {
    /// The schema metadata, with this crate's schema and encoder versions.
    pub fn to_map(&self) -> Metadata {
        [
            (metadata_key::SCHEMA_VERSION, SCHEMA_VERSION.to_string()),
            (metadata_key::ENCODER_VERSION, ENCODER_VERSION.to_owned()),
            (metadata_key::ENGINE_COMMIT, self.engine_commit.clone()),
            (metadata_key::MACRO_VERSION, self.macro_version.to_string()),
            (metadata_key::RUN_ID, self.run_id.clone()),
            (metadata_key::ACTOR_ID, self.actor_id.clone()),
            (metadata_key::MODE, self.mode.name().to_owned()),
        ]
        .into_iter()
        .collect()
    }

    /// Reads schema metadata, and rejects a shard written with another
    /// schema or encoder version.
    pub fn from_map(map: &Metadata) -> Result<Self, ContractError> {
        let get = |key: &'static str| map.get(key).ok_or(ContractError::MissingMetadata(key));
        let expect = |key: &'static str, expected: String| {
            let found = get(key)?;
            if *found == expected {
                Ok(())
            } else {
                Err(ContractError::VersionMismatch {
                    key,
                    expected,
                    found: found.clone(),
                })
            }
        };
        expect(metadata_key::SCHEMA_VERSION, SCHEMA_VERSION.to_string())?;
        expect(metadata_key::ENCODER_VERSION, ENCODER_VERSION.to_owned())?;
        let macro_version = get(metadata_key::MACRO_VERSION)?;
        Ok(Self {
            engine_commit: get(metadata_key::ENGINE_COMMIT)?.clone(),
            macro_version: macro_version
                .parse()
                .map_err(|_| ContractError::UnknownName {
                    vocabulary: metadata_key::MACRO_VERSION,
                    name: macro_version.clone(),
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
