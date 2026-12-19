use std::time::{Duration, Instant};

use mtg_bot::infer::config::{defaults, ParityPolicy};
use mtg_bots_contract::stamp::Stamp;
use tokio::task::JoinSet;

use crate::support::{acts, config, limits, request, row, serve, CheckpointDir};

const LATEST: u64 = 1;
const CLIENTS: u64 = 100;
const REQUESTS_PER_CLIENT: u64 = 20;
const ROWS_PER_REQUEST: u64 = 8;
const TOKENS: usize = 40;
const CANDIDATES: usize = 12;
const UNIFORM: f64 = 0.5;
/// Far above the 20 ms target on the L4, so a busy test machine does not
/// fail the smoke test. The measured numbers are printed.
const P99_BOUND_MS: f64 = 1_000.0;
const RUN_BOUND: Duration = Duration::from_secs(60);

#[tokio::test(flavor = "multi_thread")]
async fn one_hundred_concurrent_clients_are_served() {
    let dir = CheckpointDir::new();
    dir.add(LATEST, &Stamp::local().pairs(), None);
    dir.point_at(LATEST);
    let settings = config(
        limits(defaults::MAX_BATCH_ROWS, defaults::MAX_BATCH_WAIT),
        ParityPolicy::IfPresent,
    );
    let (server, client) = serve(&settings, dir.source()).await;
    let started = Instant::now();
    let mut clients = JoinSet::new();
    for client_id in 0..CLIENTS {
        let mut client = client.clone();
        clients.spawn(async move {
            for step in 0..REQUESTS_PER_CLIENT {
                let rows: Vec<_> = (0..ROWS_PER_REQUEST)
                    .map(|offset| {
                        row(
                            client_id * REQUESTS_PER_CLIENT + step + offset,
                            TOKENS,
                            CANDIDATES,
                        )
                    })
                    .collect();
                let response = client
                    .act(request(LATEST, &rows, vec![UNIFORM; rows.len()]))
                    .await
                    .expect("the request succeeds")
                    .into_inner();
                assert_eq!(acts(&response).len(), rows.len());
            }
        });
    }
    while let Some(joined) = clients.join_next().await {
        joined.expect("no client task panics");
    }
    let elapsed = started.elapsed();
    let snapshot = server.metrics().snapshot();
    let rows = CLIENTS * REQUESTS_PER_CLIENT * ROWS_PER_REQUEST;
    println!(
        "{rows} rows in {:.2} s: {:.0} rows/s, {:.0} requests/s, batches {} (median {} rows, largest {}), \
         latency p50 {:.2} ms p99 {:.2} ms",
        elapsed.as_secs_f64(),
        rows as f64 / elapsed.as_secs_f64(),
        (CLIENTS * REQUESTS_PER_CLIENT) as f64 / elapsed.as_secs_f64(),
        snapshot.batches,
        snapshot.batch_p50,
        snapshot.batch_max,
        snapshot.latency_p50_ms,
        snapshot.latency_p99_ms,
    );
    assert_eq!(snapshot.rows, rows);
    assert_eq!(snapshot.queue_rows, 0);
    assert!(snapshot.latency_p99_ms < P99_BOUND_MS, "{snapshot:?}");
    assert!(elapsed < RUN_BOUND, "{elapsed:?}");
    server.shutdown().await.expect("the server stops");
}
