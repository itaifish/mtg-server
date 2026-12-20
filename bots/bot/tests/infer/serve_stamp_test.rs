use std::time::Duration;

use mtg_bot::infer::config::ParityPolicy;
use mtg_bots_contract::constants::FEATURES_VERSION;
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::stamp::Stamp;
use tonic::Code;

use crate::stamp_test::{card_rows, stamped_stream, EXTRA_ROWS};
use crate::support::{acts, config, limits, request, row, serve, FakeCheckpoint, FakeSource};

const LATEST: u64 = 4;
const TOKENS: usize = 2;
const CANDIDATES: usize = 3;
const UNIFORM: f64 = 0.5;
const MAX_ROWS: usize = 64;
const WAIT: Duration = Duration::from_millis(1);

/// Serves `checkpoint` and sends one row stamped `request_stamp`. Returns the
/// number of acts, or the status code of the rejection.
pub async fn serve_one(checkpoint: Stamp, request_stamp: &Stamp) -> Result<usize, Code> {
    let fake = FakeCheckpoint {
        stamp: checkpoint,
        ..FakeCheckpoint::default()
    };
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        FakeSource::with([(LATEST, fake)], Some(LATEST)),
    )
    .await;
    assert!(server.sessions().latest().is_some(), "the checkpoint loads");
    let rows = [row(1, TOKENS, CANDIDATES)];
    let mut act = request(LATEST, &rows, vec![UNIFORM]);
    act.observations = stamped_stream(&rows, request_stamp);
    let result = client
        .act(act)
        .await
        .map(|response| acts(&response.into_inner()).len())
        .map_err(|status| status.code());
    server.shutdown().await.expect("the server stops");
    result
}

fn fewer_feature_rows() -> Stamp {
    let features = &Tables::embedded().features;
    Stamp {
        card_features: features
            .prefix_stamp(features.len() - EXTRA_ROWS)
            .expect("the prefix is shorter than the table"),
        ..Stamp::local()
    }
}

#[tokio::test]
async fn a_checkpoint_with_an_older_card_table_serves_a_newer_request() {
    let older = card_rows(Tables::embedded().cards.table().len() - EXTRA_ROWS);
    assert_eq!(serve_one(older, &Stamp::local()).await, Ok(1));
}

#[tokio::test]
async fn a_checkpoint_with_fewer_feature_rows_serves() {
    assert_eq!(
        serve_one(fewer_feature_rows(), &Stamp::local()).await,
        Ok(1)
    );
}

#[tokio::test]
async fn a_checkpoint_from_an_older_features_version_serves() {
    let mut older = fewer_feature_rows();
    older.features_version = FEATURES_VERSION - 1;
    older.card_features.sha256 = Stamp::local().card_table.sha256;
    assert_eq!(serve_one(older, &Stamp::local()).await, Ok(1));
}

#[tokio::test]
async fn a_request_with_an_older_card_table_than_the_checkpoint_is_rejected() {
    let older = card_rows(Tables::embedded().cards.table().len() - EXTRA_ROWS);
    assert_eq!(
        serve_one(Stamp::local(), &older).await,
        Err(Code::InvalidArgument)
    );
}
