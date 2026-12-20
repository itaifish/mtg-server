use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, RecordBatch, StringArray, UInt32Array, UInt64Array};
use arrow_ipc::writer::StreamWriter;
use arrow_schema::{Metadata, Schema};
use mtg_bots_contract::batch::{
    batch_to_episode, batch_to_observations, episode_to_batch, observations_to_batch,
};
use mtg_bots_contract::constants::{column, stamp_key};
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

fn policy_batch() -> RecordBatch {
    episode_to_batch(&episode(&golden().shards[POLICY_SHARD].episodes[0]))
        .expect("the episode encodes")
}

fn stale_shard(key: &'static str, value: &str) -> Vec<u8> {
    shard_with(&[(key, value.to_owned())])
}

/// An empty shard of the golden policy shard's metadata with `pairs` in
/// place of the values it has.
pub fn shard_with(pairs: &[(&'static str, String)]) -> Vec<u8> {
    let golden = golden();
    let mut map: Metadata = metadata(&golden.shards[POLICY_SHARD].metadata).to_map();
    for (key, value) in pairs {
        map.insert((*key).to_owned(), value.clone());
    }
    let schema = Arc::new(Schema::new_with_metadata(
        trajectory_schema().fields().clone(),
        map,
    ));
    let mut writer = StreamWriter::try_new(Vec::new(), &schema).expect("the writer opens");
    writer.finish().expect("the stream closes");
    writer.into_inner().expect("the sink returns")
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
fn cloning_rows_have_no_policy_version() {
    let golden = golden();
    let batch = episode_to_batch(&episode(&golden.shards[CLONING_SHARD].episodes[0]))
        .expect("the episode encodes");
    assert_eq!(
        batch
            .column_by_name(column::POLICY_VERSION)
            .expect("listed")
            .null_count(),
        batch.num_rows()
    );
    let claimed = replace(
        &batch,
        column::POLICY_VERSION,
        Arc::new(UInt64Array::from(vec![0, 0])),
    );
    assert!(matches!(
        batch_to_episode(&claimed),
        Err(ContractError::InconsistentColumn {
            column: column::POLICY_VERSION,
            ..
        })
    ));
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
fn a_shard_with_another_stamp_is_rejected() {
    let version = ShardReader::new(stale_shard(stamp_key::ENCODER_VERSION, "1").as_slice())
        .err()
        .expect("rejected");
    assert!(matches!(
        version,
        ContractError::VersionMismatch {
            key: stamp_key::ENCODER_VERSION,
            ..
        }
    ));
    let table =
        ShardReader::new(stale_shard(stamp_key::CARD_TABLE_SHA256, "renumbered").as_slice())
            .err()
            .expect("rejected");
    assert!(matches!(table, ContractError::TableMismatch { .. }));
}

#[test]
fn batches_that_disagree_with_themselves_are_rejected() {
    let batch = policy_batch();
    let rows = batch.num_rows();
    let all = |value: bool| Arc::new(BooleanArray::from(vec![value; rows]));
    assert!(matches!(
        batch_to_episode(&replace(&batch, column::TERMINAL, all(true))),
        Err(ContractError::InconsistentColumn {
            column: column::TERMINAL,
            row: 0
        })
    ));
    let skipped: Vec<u32> = (0..u32::try_from(rows).expect("small"))
        .map(|row| row * 2)
        .collect();
    assert!(matches!(
        batch_to_episode(&replace(
            &batch,
            column::STEP,
            Arc::new(UInt32Array::from(skipped))
        )),
        Err(ContractError::InconsistentColumn {
            column: column::STEP,
            row: 1
        })
    ));
    let mut both = vec![false; rows];
    both[rows - 1] = true;
    assert!(matches!(
        batch_to_episode(&replace(
            &batch,
            column::TURN_CAP,
            Arc::new(BooleanArray::from(both))
        )),
        Err(ContractError::BadEnd { .. })
    ));
    let flat_game_steps = Arc::new(UInt32Array::from(vec![3; rows]));
    assert!(matches!(
        batch_to_episode(&replace(&batch, column::GAME_STEP, flat_game_steps)),
        Err(ContractError::GameStepOrder { row: 1 })
    ));
    let mut opponents = vec!["bot:purposeful@v1"; rows];
    opponents[0] = "bot:random@v1";
    assert!(matches!(
        batch_to_episode(&replace(
            &batch,
            column::OPPONENT,
            Arc::new(StringArray::from(opponents))
        )),
        Err(ContractError::InconsistentColumn {
            column: column::OPPONENT,
            row: 1
        })
    ));
}
