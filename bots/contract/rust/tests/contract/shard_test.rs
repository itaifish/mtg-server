use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, RecordBatch, UInt32Array};
use arrow_ipc::writer::StreamWriter;
use arrow_schema::{Metadata, Schema};
use mtg_bots_contract::batch::{
    batch_to_episode, batch_to_observations, episode_to_batch, observations_to_batch,
};
use mtg_bots_contract::constants::{column, metadata_key};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::schema::trajectory_schema;
use mtg_bots_contract::shard::{ShardReader, ShardWriter};
use mtg_bots_contract::vocab::Mode;

use crate::fixtures::{episode, golden, metadata};

const POLICY_SHARD: usize = 0;
const CLONING_SHARD: usize = 1;

fn replace(batch: &RecordBatch, name: &str, array: ArrayRef) -> RecordBatch {
    let index = batch.schema().index_of(name).expect("the column exists");
    let mut columns = batch.columns().to_vec();
    columns[index] = array;
    RecordBatch::try_new(batch.schema(), columns).expect("the replacement has the column type")
}

#[test]
fn every_golden_episode_round_trips_through_a_batch() {
    for shard in golden().shards {
        for golden_episode in &shard.episodes {
            let original = episode(golden_episode);
            let batch = episode_to_batch(&original).expect("the episode encodes");
            assert_eq!(batch.num_rows(), golden_episode.steps.len());
            assert_eq!(
                batch_to_episode(&batch).expect("the batch decodes"),
                original
            );
        }
    }
}

#[test]
fn observation_batches_round_trip() {
    let golden = golden();
    let original = episode(&golden.shards[POLICY_SHARD].episodes[0]);
    let rows: Vec<_> = original
        .steps()
        .decisions()
        .map(|decision| decision.obs().clone())
        .collect();
    let batch = observations_to_batch(&rows).expect("the rows encode");
    assert_eq!(
        batch_to_observations(&batch).expect("the batch decodes"),
        rows
    );
}

#[test]
fn a_shard_refuses_episodes_of_another_mode() {
    let golden = golden();
    let cloned = episode(&golden.shards[CLONING_SHARD].episodes[0]);
    let mut writer = ShardWriter::new(Vec::new(), metadata(&golden.shards[POLICY_SHARD].metadata))
        .expect("the writer opens");
    assert!(matches!(
        writer.write(&cloned),
        Err(ContractError::ModeMismatch { mode: "selfplay" })
    ));
    assert!(Mode::BehaviorCloning.accepts(cloned.steps()));
}

#[test]
fn a_shard_with_another_encoder_version_is_rejected() {
    let golden = golden();
    let shard = &golden.shards[POLICY_SHARD];
    let mut map: Metadata = metadata(&shard.metadata).to_map();
    map.insert(metadata_key::ENCODER_VERSION, "stale");
    let schema = Arc::new(Schema::new_with_metadata(
        trajectory_schema().fields().clone(),
        map,
    ));
    let mut writer = StreamWriter::try_new(Vec::new(), &schema).expect("the writer opens");
    writer.finish().expect("the stream closes");
    let bytes = writer.into_inner().expect("the sink returns");
    let error = ShardReader::new(bytes.as_slice())
        .err()
        .expect("the reader rejects the version");
    assert!(matches!(
        error,
        ContractError::VersionMismatch {
            key: metadata_key::ENCODER_VERSION,
            ..
        }
    ));
}

#[test]
fn batches_that_disagree_with_themselves_are_rejected() {
    let golden = golden();
    let batch = episode_to_batch(&episode(&golden.shards[POLICY_SHARD].episodes[0]))
        .expect("the episode encodes");
    let early_end = replace(
        &batch,
        column::TERMINAL,
        Arc::new(BooleanArray::from(vec![true, true])),
    );
    assert!(matches!(
        batch_to_episode(&early_end),
        Err(ContractError::InconsistentColumn {
            column: column::TERMINAL,
            row: 0
        })
    ));
    let skipped_step = replace(
        &batch,
        column::STEP,
        Arc::new(UInt32Array::from(vec![0, 2])),
    );
    assert!(matches!(
        batch_to_episode(&skipped_step),
        Err(ContractError::InconsistentColumn {
            column: column::STEP,
            row: 1
        })
    ));
    let both_flags = replace(
        &batch,
        column::TRUNCATED,
        Arc::new(BooleanArray::from(vec![false, true])),
    );
    assert!(matches!(
        batch_to_episode(&both_flags),
        Err(ContractError::BadEnd { .. })
    ));
}
