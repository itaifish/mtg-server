//! A latest checkpoint that fails its checks: the service keeps serving,
//! refuses requests that name it, and says so in its metrics.

use std::time::Duration;

use mtg_bot::infer::config::ParityPolicy;
use mtg_bot::infer::parity::ParitySet;
use mtg_bot::infer::server::first_ended;
use mtg_bot::infer::sessions::Refresh;
use mtg_bots_contract::collate::collate;
use tokio::task::JoinSet;
use tonic::Code;

use crate::support::{
    checkpoint, config, fake_outputs, limits, request, row, serve, FakeCheckpoint, FakeSource,
};

const SERVED: u64 = 1;
const REJECTED: u64 = 2;
const NEXT: u64 = 3;
const TOKENS: usize = 3;
const CANDIDATES: usize = 5;
const PARITY_ROWS: u64 = 4;
const UNIFORM: f64 = 0.25;
const MAX_ROWS: usize = 64;
const WAIT: Duration = Duration::from_millis(2);
const TASK: &str = "a test task";

fn parity_for(version: u64) -> ParitySet {
    let rows: Vec<_> = (0..PARITY_ROWS)
        .map(|seed| row(seed, TOKENS, CANDIDATES))
        .collect();
    let inputs = collate(&rows);
    let output = fake_outputs(&inputs, version);
    let logits = rows
        .iter()
        .enumerate()
        .map(|(b, row)| {
            let start = b * inputs.candidates;
            output.logits[start..start + row.candidates().len()].to_vec()
        })
        .collect();
    ParitySet {
        rows,
        logits,
        values: output.values,
    }
}

/// A checkpoint whose parity rows hold the outputs of `expected`.
fn checked_against(expected: u64) -> FakeCheckpoint {
    FakeCheckpoint {
        parity: Some(parity_for(expected)),
        ..FakeCheckpoint::default()
    }
}

#[tokio::test]
async fn a_rejected_latest_is_refused_and_flagged_until_the_next_one_passes() {
    let source = FakeSource::with(
        [
            (SERVED, checked_against(SERVED)),
            (REJECTED, checked_against(SERVED)),
            (NEXT, checked_against(NEXT)),
        ],
        Some(SERVED),
    );
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::Required),
        source.clone(),
    )
    .await;
    source.point_at(REJECTED);
    assert!(server.sessions().refresh().await.is_err());
    assert_eq!(server.sessions().rejected(), Some(checkpoint(REJECTED)));
    assert!(server.metrics().snapshot().latest_rejected);
    let status = client
        .act(request(
            REJECTED,
            &[row(1, TOKENS, CANDIDATES)],
            vec![UNIFORM],
        ))
        .await
        .expect_err("the rejected checkpoint does not serve");
    assert_eq!(status.code(), Code::FailedPrecondition, "{status:?}");

    source.point_at(NEXT);
    assert_eq!(
        server
            .sessions()
            .refresh()
            .await
            .expect("the next one passes"),
        Refresh::Swapped(checkpoint(NEXT))
    );
    assert_eq!(server.sessions().rejected(), None);
    assert!(!server.metrics().snapshot().latest_rejected);
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn a_latest_rejected_at_start_falls_back_to_the_newest_earlier_one_that_passes() {
    let source = FakeSource::with(
        [
            (SERVED, checked_against(SERVED)),
            (REJECTED, checked_against(SERVED)),
            (NEXT, checked_against(SERVED)),
        ],
        Some(NEXT),
    );
    let (server, _client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::Required),
        source,
    )
    .await;
    let latest = server
        .sessions()
        .latest()
        .expect("an earlier checkpoint serves");
    assert_eq!(latest.checkpoint(), &checkpoint(SERVED));
    assert_eq!(server.sessions().rejected(), Some(checkpoint(NEXT)));
    assert_eq!(server.metrics().snapshot().parity_failures, 2);
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn a_background_task_that_ends_is_reported() {
    let mut tasks = JoinSet::new();
    tasks.spawn(async { TASK });
    let error = first_ended(&mut tasks).await.to_string();
    assert!(error.contains(TASK), "{error}");
}

#[tokio::test]
async fn a_background_task_that_panics_is_reported() {
    let mut tasks: JoinSet<&'static str> = JoinSet::new();
    tasks.spawn(async { panic!("{TASK} panicked") });
    let error = first_ended(&mut tasks).await.to_string();
    assert!(error.contains("panic"), "{error}");
}
