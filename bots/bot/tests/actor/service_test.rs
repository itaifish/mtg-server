use std::fs;
use std::future::pending;
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroUsize;
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use mtg_bot::infer::config::{BatchLimits, Device, InferConfig, ParityPolicy, PrivateAddr};
use mtg_bot::infer::loader::{files, DirectorySource};
use mtg_bot::infer::server::start;
use mtg_bot::policy::remote::RemotePolicy;
use mtg_bot::schedule::ActorMode;
use mtg_bot::spot::StopFlag;
use mtg_bots_contract::episode::{CheckpointId, Opponent};
use tempfile::TempDir;
use tokio::runtime::Builder;

use crate::support::{
    actor, dir_store, environment, repo_root, settings, shard_episodes, SharedOutput,
};

const FIXTURE_CHECKPOINT: &str = "fixture-u00000001";
const GAMES: u64 = 4;
const IN_FLIGHT: usize = 4;
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;
const BATCH_ROWS: usize = 1024;
const BATCH_WAIT: Duration = Duration::from_millis(2);
const NEVER: Duration = Duration::from_secs(3600);

/// A checkpoint root holding the parity fixture and a `latest.json` that
/// names it.
fn checkpoint_root() -> TempDir {
    let root = TempDir::new().expect("a temporary directory");
    let source = repo_root()
        .join("bots/bot/fixtures/parity")
        .join(FIXTURE_CHECKPOINT);
    let target = root.path().join(FIXTURE_CHECKPOINT);
    fs::create_dir(&target).expect("the checkpoint directory");
    for name in [files::MODEL, files::PARITY] {
        fs::copy(source.join(name), target.join(name)).expect("the fixture copies");
    }
    fs::write(
        root.path().join(files::LATEST),
        format!(r#"{{"checkpoint_id": "{FIXTURE_CHECKPOINT}"}}"#),
    )
    .expect("latest.json writes");
    root
}

/// Runs `mtg-bot infer`'s service on the CPU in a background thread.
fn serve(root: &TempDir) -> SocketAddr {
    let config = InferConfig {
        bind: PrivateAddr::new(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .expect("loopback is private"),
        checkpoints: root.path().to_owned(),
        device: Device::Cpu,
        batch: BatchLimits {
            max_rows: NonZeroUsize::new(BATCH_ROWS).expect("not zero"),
            max_wait: BATCH_WAIT,
            ..BatchLimits::default()
        },
        resident_sessions: NonZeroUsize::new(1).expect("not zero"),
        poll_interval: NEVER,
        metrics_interval: NEVER,
        parity: ParityPolicy::Required,
        max_message_bytes: MAX_MESSAGE_BYTES,
    };
    let source = Arc::new(DirectorySource::new(
        root.path(),
        Device::Cpu,
        environment(),
    ));
    let (address, receive) = channel();
    thread::spawn(move || {
        let runtime = Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("the runtime starts");
        runtime.block_on(async {
            let server = start(&config, source).await.expect("the service starts");
            address.send(server.local_addr()).expect("the test waits");
            pending::<()>().await;
        });
    });
    receive.recv().expect("the service reports its address")
}

#[test]
fn an_actor_plays_through_the_inference_service_on_a_learner_checkpoint() {
    let root = checkpoint_root();
    let endpoint = serve(&root).to_string();
    let policy = RemotePolicy::connect(&endpoint, MAX_MESSAGE_BYTES).expect("the actor connects");
    let checkpoint: CheckpointId = FIXTURE_CHECKPOINT.parse().expect("a checkpoint id");
    let mut sessions = RemotePolicy::connect(&endpoint, MAX_MESSAGE_BYTES).expect("connects");
    assert_eq!(
        sessions.sessions().expect("sessions list"),
        vec![checkpoint.clone()]
    );
    let dir = TempDir::new().expect("a temporary directory");
    let summary = actor(
        ActorMode::SelfPlay { past_share: 0.0 },
        policy,
        Some(checkpoint.clone()),
        dir_store(dir.path()),
        settings(IN_FLIGHT, GAMES),
        StopFlag::default(),
        SharedOutput::default(),
    )
    .run()
    .expect("the actor runs");
    assert_eq!(summary.games_finished, GAMES, "{summary:?}");
    let episodes: Vec<_> = shard_episodes(dir.path())
        .into_iter()
        .flat_map(|(_, shard)| shard)
        .collect();
    assert_eq!(episodes.len() as u64, 2 * GAMES);
    for episode in episodes {
        assert_eq!(episode.policy_version(), Some(checkpoint.policy_version()));
        assert_eq!(
            episode.game().opponent,
            Opponent::Checkpoint(checkpoint.clone())
        );
    }
}
