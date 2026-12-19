use std::sync::Arc;

use arrow_ipc::writer::StreamWriter;
use arrow_schema::Schema;
use mtg_bots_contract::batch::observations_to_batch;
use mtg_bots_contract::constants::stamp_key;
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::metadata::stamp_metadata;
use mtg_bots_contract::observations::{decode_observations, encode_observations};
use mtg_bots_contract::schema::observation_schema;
use mtg_bots_contract::stamp::Stamp;

use crate::fixtures::golden_rows;

fn stream(stamp: &Stamp, batches: usize) -> Vec<u8> {
    let schema = Arc::new(Schema::new_with_metadata(
        observation_schema().fields().clone(),
        stamp_metadata(stamp),
    ));
    let batch = observations_to_batch(&golden_rows())
        .expect("encodes")
        .with_schema(schema.clone())
        .expect("same fields");
    let mut writer = StreamWriter::try_new(Vec::new(), &schema).expect("opens");
    for _ in 0..batches {
        writer.write(&batch).expect("writes");
    }
    writer.finish().expect("closes");
    writer.into_inner().expect("returns")
}

#[test]
fn a_request_stream_round_trips() {
    let rows = golden_rows();
    let bytes = encode_observations(&rows).expect("encodes");
    assert_eq!(
        decode_observations(&bytes, Tables::embedded()).expect("decodes"),
        rows
    );
}

#[test]
fn a_request_with_another_encoder_version_is_rejected() {
    let stale = Stamp {
        encoder_version: 1,
        ..Stamp::local()
    };
    let error = decode_observations(&stream(&stale, 1), Tables::embedded()).expect_err("rejected");
    assert!(matches!(
        error,
        ContractError::VersionMismatch {
            key: stamp_key::ENCODER_VERSION,
            ..
        }
    ));
}

#[test]
fn a_request_needs_exactly_one_batch() {
    let local = Stamp::local();
    assert!(matches!(
        decode_observations(&stream(&local, 0), Tables::embedded()),
        Err(ContractError::NoBatch)
    ));
    assert!(matches!(
        decode_observations(&stream(&local, 2), Tables::embedded()),
        Err(ContractError::ExtraBatch)
    ));
}
