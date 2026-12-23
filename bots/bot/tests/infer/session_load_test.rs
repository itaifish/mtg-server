use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use mtg_bot::infer::config::ParityPolicy;
use mtg_bot::infer::proto::policy_client::PolicyClient;
use mtg_bot::infer::server::RunningServer;
use tokio::task::JoinSet;
use tonic::transport::Channel;

use crate::support::{acts, config, limits, request, row, serve, FakeCheckpoint, FakeSource};

const LATEST: u64 = 10;
const PAST: [u64; 3] = [1, 2, 3];
const LOAD: Duration = Duration::from_millis(150);
const TOKENS: usize = 3;
const CANDIDATES: usize = 4;
const UNIFORM: f64 = 0.5;
const MAX_ROWS: usize = 64;
const WAIT: Duration = Duration::from_millis(1);
/// The latest checkpoint and one past checkpoint.
const TWO_SESSIONS: usize = 2;
const ROUNDS: u64 = 3;
const MILLIS_PER_SECOND: f64 = 1_000.0;

async fn serving(resident: usize) -> (RunningServer, PolicyClient<Channel>) {
    let slow = FakeCheckpoint {
        load_delay: LOAD,
        ..FakeCheckpoint::default()
    };
    let source = FakeSource::with(
        PAST.iter()
            .map(|version| (*version, slow.clone()))
            .chain([(LATEST, FakeCheckpoint::default())]),
        Some(LATEST),
    );
    let mut settings = config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent);
    settings.resident_sessions = NonZeroUsize::new(resident).expect("a test holds sessions");
    serve(&settings, source).await
}

async fn timed_act(client: &mut PolicyClient<Channel>, version: u64) -> Duration {
    let rows = [row(version, TOKENS, CANDIDATES)];
    let started = Instant::now();
    let response = client
        .act(request(version, &rows, vec![UNIFORM]))
        .await
        .expect("the request succeeds")
        .into_inner();
    assert_eq!(acts(&response).len(), rows.len());
    started.elapsed()
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * MILLIS_PER_SECOND
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_that_waits_for_a_load_shows_only_in_the_request_latency() {
    let (server, mut client) = serving(TWO_SESSIONS).await;
    let [first, second, _] = PAST;
    for _ in 0..ROUNDS {
        for version in [first, second] {
            let took = timed_act(&mut client, version).await;
            assert!(took >= LOAD, "{version} answered in {took:?}");
        }
    }
    let snapshot = server.metrics().snapshot();
    let misses = 2 * ROUNDS;
    assert_eq!(snapshot.session_loads, 1 + misses, "{snapshot:?}");
    assert_eq!(snapshot.session_evictions, misses - 1, "{snapshot:?}");
    assert!(snapshot.latency_p99_ms < millis(LOAD), "{snapshot:?}");
    assert!(snapshot.request_p99_ms >= millis(LOAD), "{snapshot:?}");
    assert!(
        snapshot.longest_load_seconds >= LOAD.as_secs_f64(),
        "{snapshot:?}"
    );
    server.shutdown().await.expect("the server stops");
}

#[tokio::test(flavor = "multi_thread")]
async fn loads_run_one_at_a_time_while_a_resident_checkpoint_answers() {
    let (server, client) = serving(PAST.len() + 1).await;
    let mut misses = JoinSet::new();
    for version in PAST {
        let mut client = client.clone();
        misses.spawn(async move { timed_act(&mut client, version).await });
    }
    tokio::time::sleep(LOAD / 2).await;
    let resident = timed_act(&mut client.clone(), LATEST).await;
    let mut slowest = Duration::ZERO;
    while let Some(took) = misses.join_next().await {
        slowest = slowest.max(took.expect("no client task panics"));
    }
    let loads = u32::try_from(PAST.len()).expect("three loads");
    assert!(
        slowest >= LOAD * loads,
        "the last miss answered in {slowest:?}"
    );
    assert!(
        resident < LOAD,
        "the latest checkpoint answered in {resident:?}"
    );
    let snapshot = server.metrics().snapshot();
    assert_eq!(snapshot.session_evictions, 0, "{snapshot:?}");
    server.shutdown().await.expect("the server stops");
}
