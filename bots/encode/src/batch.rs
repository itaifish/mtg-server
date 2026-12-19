//! One episode as the Arrow record batch a shard holds.

use std::sync::Arc;

use arrow_array::RecordBatch;
use arrow_schema::Schema;
use mtg_bots_contract::batch::episode_to_batch;
use mtg_bots_contract::episode::Episode;
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_bots_contract::schema::trajectory_schema;
use mtg_bots_contract::ContractError;

use crate::error::EncodeError;

/// The episode's record batch with the shard's schema metadata, which holds
/// the compatibility stamp (`encoder_version` among it) and the shard facts.
/// `ShardWriter` in `mtg-bots-contract` writes the same batch.
pub fn episode_batch(
    episode: &Episode,
    metadata: &ShardMetadata,
) -> Result<RecordBatch, EncodeError> {
    let schema = Arc::new(Schema::new_with_metadata(
        trajectory_schema().fields().clone(),
        metadata.to_map(),
    ));
    let batch = episode_to_batch(episode)?;
    Ok(batch.with_schema(schema).map_err(ContractError::from)?)
}
