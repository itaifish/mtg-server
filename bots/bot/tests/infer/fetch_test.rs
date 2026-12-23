//! `FetchingSource`: a checkpoint missing from the checkpoint root loads
//! from a directory laid out like the run bucket.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use mtg_bot::infer::config::{Device, ParityPolicy};
use mtg_bot::infer::error::LoadError;
use mtg_bot::infer::fetch::{remote_key, FetchingSource};
use mtg_bot::infer::loader::{files, CheckpointSource, DirectorySource};
use mtg_bot::shard::keys;
use mtg_bot::store::DirStore;
use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::tensors::ObsRow;
use tempfile::TempDir;

use crate::support::{
    acts, checkpoint, config, environment, limits, request, row, serve, CheckpointDir, RUN_ID,
};

const LATEST: u64 = 7;
const PRUNED: u64 = 3;
const MISSING: u64 = 1;
const PARITY_ROWS: u64 = 4;
const TOKENS: usize = 3;
const CANDIDATES: usize = 2;
const UNIFORM: f64 = 0.5;
const MAX_ROWS: usize = 16;
const WAIT: Duration = Duration::from_millis(1);
const OTHER_RUN: &str = "warm-run";
const OTHER_UPDATE: u64 = 400;

fn parity_rows() -> Vec<ObsRow> {
    (0..PARITY_ROWS)
        .map(|seed| row(seed, TOKENS, CANDIDATES))
        .collect()
}

/// A checkpoint root, a bucket and a scratch directory. The bucket holds
/// `PRUNED` and the root holds `LATEST`.
struct Host {
    root: CheckpointDir,
    bucket: TempDir,
    scratch: TempDir,
}

impl Host {
    fn new() -> Self {
        let host = Self {
            root: CheckpointDir::new(),
            bucket: tempfile::tempdir().expect("a temporary directory"),
            scratch: tempfile::tempdir().expect("a temporary directory"),
        };
        host.root
            .add(LATEST, &Stamp::local().pairs(), Some(parity_rows()));
        host.root.point_at(LATEST);
        let written = host
            .root
            .add(PRUNED, &Stamp::local().pairs(), Some(parity_rows()));
        let id = checkpoint(PRUNED);
        for name in [files::MODEL, files::PARITY] {
            let key = host.bucket.path().join(remote_key(&id, name));
            fs::create_dir_all(key.parent().expect("a key has a parent"))
                .expect("the prefix is created");
            fs::rename(written.join(name), key).expect("the file moves to the bucket");
        }
        fs::remove_dir(written).expect("the pruned directory is removed");
        host
    }

    fn source(&self) -> FetchingSource {
        FetchingSource::new(
            DirectorySource::new(self.root.path(), Device::Cpu, environment()),
            Box::new(DirStore::new(self.bucket.path())),
            self.scratch.path(),
        )
    }
}

fn is_empty(dir: &Path) -> bool {
    fs::read_dir(dir)
        .expect("the directory exists")
        .next()
        .is_none()
}

#[test]
fn a_checkpoint_missing_from_the_root_loads_from_the_bucket() {
    let host = Host::new();
    let loaded = host
        .source()
        .load(&checkpoint(PRUNED))
        .expect("the fetched checkpoint loads");
    assert!(loaded.parity.is_some());
    assert!(!host
        .root
        .path()
        .join(checkpoint(PRUNED).to_string())
        .exists());
    assert!(is_empty(host.scratch.path()));
}

#[test]
fn a_checkpoint_on_disk_loads_from_disk() {
    let host = Host::new();
    fs::remove_dir_all(host.bucket.path().join(keys::RUNS)).expect("the bucket is emptied");
    let loaded = host
        .source()
        .load(&checkpoint(LATEST))
        .expect("the local checkpoint loads");
    assert!(loaded.parity.is_some());
}

#[test]
fn a_checkpoint_in_neither_place_is_not_found() {
    let host = Host::new();
    let error = host
        .source()
        .load(&checkpoint(MISSING))
        .err()
        .expect("the load fails");
    assert!(
        matches!(&error, LoadError::NotFetched(id) if *id == checkpoint(MISSING)),
        "{error}"
    );
    assert!(is_empty(host.scratch.path()));
}

#[test]
fn latest_and_earlier_read_the_root() {
    let host = Host::new();
    let source = host.source();
    assert_eq!(
        source.latest().expect("latest.json reads"),
        Some(checkpoint(LATEST))
    );
    assert!(source
        .earlier(&checkpoint(LATEST))
        .expect("the root lists")
        .is_empty());
}

#[test]
fn a_checkpoint_is_fetched_from_the_run_that_wrote_it() {
    let other = CheckpointId::new(OTHER_RUN, OTHER_UPDATE).expect("the run id is not empty");
    assert_eq!(
        remote_key(&other, files::MODEL),
        format!(
            "{}/{OTHER_RUN}/{}/{other}/{}",
            keys::RUNS,
            keys::CHECKPOINTS,
            files::MODEL
        )
    );
    assert!(remote_key(&checkpoint(PRUNED), files::PARITY)
        .starts_with(&format!("{}/{RUN_ID}/", keys::RUNS)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_service_serves_a_past_checkpoint_from_the_bucket() {
    let host = Host::new();
    let (server, mut client) = serve(
        &config(limits(MAX_ROWS, WAIT), ParityPolicy::Required),
        Arc::new(host.source()),
    )
    .await;
    let rows = [row(PRUNED, TOKENS, CANDIDATES)];
    let response = client
        .act(request(PRUNED, &rows, vec![UNIFORM]))
        .await
        .expect("the request succeeds")
        .into_inner();
    assert_eq!(response.policy_version, PRUNED);
    assert_eq!(acts(&response).len(), rows.len());
    server.shutdown().await.expect("the server stops");
}
