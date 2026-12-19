use std::sync::Arc;
use std::time::Duration;

use arrow_ipc::writer::StreamWriter;
use arrow_schema::Schema;
use mtg_bot::infer::config::ParityPolicy;
use mtg_bot::infer::error::LoadError;
use mtg_bots_contract::batch::observations_to_batch;
use mtg_bots_contract::constants::stamp_key;
use mtg_bots_contract::ids::{TableStamp, Tables};
use mtg_bots_contract::metadata::stamp_metadata;
use mtg_bots_contract::schema::observation_schema;
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::ContractError;
use tonic::Code;

use crate::support::{
    checkpoint, config, limits, request, row, serve, CheckpointDir, FakeCheckpoint, FakeSource,
};

const LATEST: u64 = 4;
const TOKENS: usize = 2;
const CANDIDATES: usize = 3;
const UNIFORM: f64 = 0.5;
const MAX_ROWS: usize = 64;
const WAIT: Duration = Duration::from_millis(1);
const EXTRA_ROWS: usize = 1;

fn with_encoder_version(version: u32) -> Stamp {
    Stamp {
        encoder_version: version,
        ..Stamp::local()
    }
}

fn card_rows(rows: usize) -> Stamp {
    let cards = &Tables::embedded().cards;
    let card_table = if rows > cards.table().len() {
        TableStamp {
            rows,
            ..cards.table().stamp()
        }
    } else {
        cards
            .table()
            .prefix_stamp(rows)
            .expect("the prefix is shorter than the table")
    };
    Stamp {
        card_table,
        ..Stamp::local()
    }
}

/// Loads a checkpoint stamped with `pairs` from disk and returns why it was
/// rejected.
async fn rejection(pairs: &[(&str, String)]) -> LoadError {
    let dir = CheckpointDir::new();
    dir.add(LATEST, pairs, None);
    dir.point_at(LATEST);
    let (server, _client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        dir.source(),
    )
    .await;
    assert!(
        server.sessions().latest().is_none(),
        "a mismatched checkpoint serves"
    );
    assert_eq!(server.metrics().snapshot().load_failures, 1);
    let error = server.sessions().resolve(&checkpoint(LATEST)).await;
    server.shutdown().await.expect("the server stops");
    error
        .err()
        .expect("the checkpoint is rejected again on request")
}

#[tokio::test]
async fn a_checkpoint_with_another_encoder_version_is_rejected() {
    let stamp = with_encoder_version(Stamp::local().encoder_version + 1);
    let error = rejection(&stamp.pairs()).await;
    assert!(
        matches!(
            error,
            LoadError::Contract(ContractError::VersionMismatch { .. })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_checkpoint_with_a_newer_card_table_is_rejected() {
    let stamp = card_rows(Tables::embedded().cards.table().len() + EXTRA_ROWS);
    let error = rejection(&stamp.pairs()).await;
    assert!(
        matches!(error, LoadError::Contract(ContractError::NewerTable { .. })),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_checkpoint_without_a_stamp_is_rejected() {
    let error = rejection(&[]).await;
    assert!(
        matches!(
            error,
            LoadError::Contract(ContractError::MissingMetadata(stamp_key::SCHEMA_VERSION))
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_request_stamp_that_differs_from_the_checkpoint_stamp_is_rejected() {
    let older = card_rows(Tables::embedded().cards.table().len() - EXTRA_ROWS);
    let fake = FakeCheckpoint {
        stamp: older,
        ..FakeCheckpoint::default()
    };
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with([(LATEST, fake)], Some(LATEST)),
    )
    .await;
    assert!(
        server.sessions().latest().is_some(),
        "a prefix stamp is accepted"
    );
    let status = client
        .act(request(
            LATEST,
            &[row(1, TOKENS, CANDIDATES)],
            vec![UNIFORM],
        ))
        .await
        .expect_err("the stamps differ");
    assert_eq!(status.code(), Code::InvalidArgument);
    server.shutdown().await.expect("the server stops");
}

fn stamped_stream(rows: &[ObsRow], stamp: &Stamp) -> Vec<u8> {
    let schema = Arc::new(Schema::new_with_metadata(
        observation_schema().fields().clone(),
        stamp_metadata(stamp),
    ));
    let batch = observations_to_batch(rows)
        .expect("the rows encode")
        .with_schema(schema.clone())
        .expect("only the metadata differs");
    let mut writer = StreamWriter::try_new(Vec::new(), &schema).expect("the stream starts");
    writer.write(&batch).expect("the batch writes");
    writer.finish().expect("the stream ends");
    writer.into_inner().expect("the stream is in memory")
}

#[tokio::test]
async fn a_request_with_another_encoder_version_is_rejected() {
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with([(LATEST, FakeCheckpoint::default())], Some(LATEST)),
    )
    .await;
    let rows = [row(1, TOKENS, CANDIDATES)];
    let mut bad = request(LATEST, &rows, vec![UNIFORM]);
    bad.observations = stamped_stream(
        &rows,
        &with_encoder_version(Stamp::local().encoder_version + 1),
    );
    let status = client.act(bad).await.expect_err("the stamp is rejected");
    assert_eq!(status.code(), Code::InvalidArgument);
    assert!(
        status.message().contains(stamp_key::ENCODER_VERSION),
        "{status:?}"
    );
    server.shutdown().await.expect("the server stops");
}
