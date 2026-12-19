use std::sync::Arc;
use std::time::{Duration, Instant};

use mtg_bot::infer::config::ParityPolicy;
use tokio::task::JoinSet;

use crate::support::{
    acts, config, limits, request, row, serve, Calls, FakeCheckpoint, FakeSource,
};

const LATEST: u64 = 1;
const CLIENTS: u64 = 32;
const TOKENS: usize = 3;
const CANDIDATES: usize = 4;
const UNIFORM: f64 = 0.5;
const SLOW_RUN: Duration = Duration::from_millis(20);
const LONG_WAIT: Duration = Duration::from_millis(50);
const SHORT_WAIT: Duration = Duration::from_millis(2);
const SMALL_BATCH: usize = 8;
const LARGE_BATCH: usize = 1024;
/// A lone request waits at most the 2 ms budget for company. The bound
/// leaves room for a loaded test machine.
const LONE_REQUEST_BOUND: Duration = Duration::from_millis(250);

fn slow_source() -> Arc<FakeSource> {
    let fake = FakeCheckpoint {
        delay: SLOW_RUN,
        ..FakeCheckpoint::default()
    };
    FakeSource::with([(LATEST, fake)], Some(LATEST))
}

fn batches(calls: &Calls) -> Vec<usize> {
    calls
        .batches
        .lock()
        .expect("no test panics while holding the lock")
        .clone()
}

async fn fire(max_rows: usize, wait: Duration) -> Vec<usize> {
    let source = slow_source();
    let (server, client) = serve(
        &config(limits(max_rows, wait), ParityPolicy::IfPresent),
        source.clone(),
    )
    .await;
    let mut clients = JoinSet::new();
    for seed in 0..CLIENTS {
        let mut client = client.clone();
        clients.spawn(async move {
            let response = client
                .act(request(
                    LATEST,
                    &[row(seed, TOKENS, CANDIDATES)],
                    vec![UNIFORM],
                ))
                .await
                .expect("the request succeeds")
                .into_inner();
            assert_eq!(acts(&response).len(), 1);
        });
    }
    while let Some(joined) = clients.join_next().await {
        joined.expect("the client task finishes");
    }
    server.shutdown().await.expect("the server stops");
    batches(&source.calls)
}

#[tokio::test]
async fn concurrent_requests_share_batches() {
    let sizes = fire(LARGE_BATCH, LONG_WAIT).await;
    assert_eq!(sizes.iter().sum::<usize>(), CLIENTS as usize);
    assert!(
        sizes.len() < CLIENTS as usize,
        "every request ran alone: {sizes:?}"
    );
}

#[tokio::test]
async fn a_batch_never_holds_more_than_max_rows() {
    let sizes = fire(SMALL_BATCH, LONG_WAIT).await;
    assert_eq!(sizes.iter().sum::<usize>(), CLIENTS as usize);
    assert!(sizes.iter().all(|size| *size <= SMALL_BATCH), "{sizes:?}");
}

#[tokio::test]
async fn a_request_larger_than_max_rows_runs_as_one_batch() {
    let source = FakeSource::with([(LATEST, FakeCheckpoint::default())], Some(LATEST));
    let (server, mut client) = serve(
        &config(limits(SMALL_BATCH, SHORT_WAIT), ParityPolicy::IfPresent),
        source.clone(),
    )
    .await;
    let rows: Vec<_> = (0..CLIENTS)
        .map(|seed| row(seed, TOKENS, CANDIDATES))
        .collect();
    let response = client
        .act(request(LATEST, &rows, vec![UNIFORM; rows.len()]))
        .await
        .expect("the request succeeds")
        .into_inner();
    assert_eq!(acts(&response).len(), rows.len());
    assert_eq!(batches(&source.calls), [rows.len()]);
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn a_lone_request_does_not_wait_past_the_budget() {
    let source = FakeSource::with([(LATEST, FakeCheckpoint::default())], Some(LATEST));
    let (server, mut client) = serve(
        &config(limits(LARGE_BATCH, SHORT_WAIT), ParityPolicy::IfPresent),
        source,
    )
    .await;
    let started = Instant::now();
    client
        .act(request(
            LATEST,
            &[row(1, TOKENS, CANDIDATES)],
            vec![UNIFORM],
        ))
        .await
        .expect("the request succeeds");
    assert!(
        started.elapsed() < LONE_REQUEST_BOUND,
        "{:?}",
        started.elapsed()
    );
    server.shutdown().await.expect("the server stops");
}
