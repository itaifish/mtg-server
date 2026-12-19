use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use mtg_bot::infer::config::{defaults, ParityPolicy};
use mtg_bot::infer::error::LoadError;
use mtg_bot::infer::parity::ParitySet;
use mtg_bot::infer::proto::Empty;
use mtg_bot::infer::sessions::Refresh;
use mtg_bots_contract::collate::collate;
use tokio::task::JoinSet;

use crate::support::{
    acts, checkpoint, config, eventually, fake_outputs, limits, request, row, serve,
    FakeCheckpoint, FakeSource,
};

const FIRST: u64 = 1;
const SWAPS: u64 = 6;
const CLIENTS: usize = 16;
const TOKENS: usize = 3;
const CANDIDATES: usize = 5;
const PARITY_ROWS: u64 = 8;
const UNIFORM: f64 = 0.25;
const MAX_ROWS: usize = 256;
const WAIT: Duration = Duration::from_millis(2);
const RUN: Duration = Duration::from_millis(3);
const BETWEEN_SWAPS: Duration = Duration::from_millis(40);

/// A parity set with the fake network's outputs for `version`.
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

fn passing(version: u64) -> FakeCheckpoint {
    FakeCheckpoint {
        parity: Some(parity_for(version)),
        delay: RUN,
        ..FakeCheckpoint::default()
    }
}

#[tokio::test]
async fn swapping_the_latest_checkpoint_while_serving_drops_no_request() {
    let source = FakeSource::with(
        (FIRST..=SWAPS).map(|version| (version, passing(version))),
        Some(FIRST),
    );
    let (server, client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::Required),
        source.clone(),
    )
    .await;
    let stop = Arc::new(AtomicBool::new(false));
    let served = Arc::new(AtomicUsize::new(0));
    let on_last = Arc::new(AtomicUsize::new(0));
    let mut clients = JoinSet::new();
    for seed in 0..CLIENTS {
        let (mut client, stop, served, on_last) = (
            client.clone(),
            stop.clone(),
            served.clone(),
            on_last.clone(),
        );
        clients.spawn(async move {
            let mut versions = Vec::new();
            while !stop.load(Ordering::SeqCst) {
                let sessions = client
                    .sessions(Empty {})
                    .await
                    .expect("sessions answers")
                    .into_inner();
                let latest = sessions.sessions[0].policy_version;
                let rows = [row(seed as u64, TOKENS, CANDIDATES)];
                let response = client
                    .act(request(latest, &rows, vec![UNIFORM]))
                    .await
                    .expect("no request fails during a swap")
                    .into_inner();
                assert_eq!(response.policy_version, latest);
                assert_eq!(acts(&response).len(), 1);
                versions.push(latest);
                served.fetch_add(1, Ordering::SeqCst);
                if latest == SWAPS {
                    on_last.fetch_add(1, Ordering::SeqCst);
                }
            }
            versions
        });
    }
    for version in FIRST + 1..=SWAPS {
        tokio::time::sleep(BETWEEN_SWAPS).await;
        source.point_at(version);
        assert_eq!(
            server
                .sessions()
                .refresh()
                .await
                .expect("the checkpoint passes"),
            Refresh::Swapped(checkpoint(version))
        );
    }
    eventually(|| on_last.load(Ordering::SeqCst) >= CLIENTS).await;
    stop.store(true, Ordering::SeqCst);
    let mut seen = Vec::new();
    while let Some(joined) = clients.join_next().await {
        seen.extend(joined.expect("no client task panics"));
    }
    assert!(seen.contains(&FIRST) && seen.contains(&SWAPS), "{seen:?}");
    assert!(server.sessions().list().len() <= defaults::RESIDENT_SESSIONS);
    assert_eq!(server.metrics().snapshot().swaps, SWAPS);
    assert!(served.load(Ordering::SeqCst) > CLIENTS);
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn a_parity_failure_keeps_the_old_checkpoint_serving() {
    let broken = FakeCheckpoint {
        parity: Some(parity_for(FIRST)),
        ..FakeCheckpoint::default()
    };
    let source = FakeSource::with([(FIRST, passing(FIRST)), (SWAPS, broken)], Some(FIRST));
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::Required),
        source.clone(),
    )
    .await;
    source.point_at(SWAPS);
    let rejected = server.sessions().refresh().await;
    assert!(
        matches!(rejected, Err(LoadError::Parity { .. })),
        "{rejected:?}"
    );
    let latest = server.sessions().latest().expect("a checkpoint serves");
    assert_eq!(latest.checkpoint(), &checkpoint(FIRST));
    assert_eq!(server.metrics().snapshot().parity_failures, 1);
    let loads = source.calls.loads.load(Ordering::SeqCst);
    assert_eq!(
        server.sessions().refresh().await.expect("no new pointer"),
        Refresh::Unchanged
    );
    assert_eq!(
        source.calls.loads.load(Ordering::SeqCst),
        loads,
        "the rejected checkpoint was retried"
    );
    let response = client
        .act(request(FIRST, &[row(1, TOKENS, CANDIDATES)], vec![UNIFORM]))
        .await
        .expect("the old checkpoint still serves")
        .into_inner();
    assert_eq!(response.policy_version, FIRST);
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn a_checkpoint_without_parity_rows_is_rejected_when_parity_is_required() {
    let source = FakeSource::with([(FIRST, FakeCheckpoint::default())], Some(FIRST));
    let (server, _client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::Required),
        source,
    )
    .await;
    assert!(server.sessions().latest().is_none());
    assert_eq!(server.metrics().snapshot().load_failures, 1);
    server.shutdown().await.expect("the server stops");
}

#[tokio::test]
async fn at_most_the_resident_cap_stays_loaded_and_the_latest_is_never_evicted() {
    let source = FakeSource::with(
        (FIRST..=SWAPS).map(|version| (version, FakeCheckpoint::default())),
        Some(SWAPS),
    );
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::IfPresent),
        source,
    )
    .await;
    for version in FIRST..SWAPS {
        client
            .act(request(
                version,
                &[row(version, TOKENS, CANDIDATES)],
                vec![UNIFORM],
            ))
            .await
            .expect("the past checkpoint serves");
        let resident: Vec<u64> = server
            .sessions()
            .list()
            .iter()
            .map(|resident| resident.checkpoint().policy_version())
            .collect();
        assert!(
            resident.len() <= defaults::RESIDENT_SESSIONS,
            "{resident:?}"
        );
        assert_eq!(resident[0], SWAPS);
        assert!(resident.contains(&version));
    }
    server.shutdown().await.expect("the server stops");
}
