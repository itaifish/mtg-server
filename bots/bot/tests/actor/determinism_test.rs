use mtg_bot::policy::remote::RemotePolicy;
use mtg_bot::policy::NoNetwork;
use mtg_bot::schedule::ActorMode;
use mtg_bot::spot::StopFlag;
use tempfile::TempDir;

use crate::support::{
    actor, checkpoint, dir_store, files, serve, settings, FakeService, SharedOutput,
};

const GAMES: u64 = 4;
const IN_FLIGHT: usize = 2;
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

fn cloning_run() -> Vec<(String, Vec<u8>)> {
    let dir = TempDir::new().expect("a temporary directory");
    actor(
        ActorMode::BehaviorCloning,
        NoNetwork,
        None,
        dir_store(dir.path()),
        settings(IN_FLIGHT, GAMES),
        StopFlag::default(),
        SharedOutput::default(),
    )
    .run()
    .expect("the actor runs");
    files(dir.path())
}

fn self_play_run(endpoint: &str) -> Vec<(String, Vec<u8>)> {
    let dir = TempDir::new().expect("a temporary directory");
    let policy = RemotePolicy::connect(endpoint, MAX_MESSAGE_BYTES).expect("the actor connects");
    actor(
        ActorMode::SelfPlay { past_share: 0.0 },
        policy,
        Some(checkpoint(3)),
        dir_store(dir.path()),
        settings(IN_FLIGHT, GAMES),
        StopFlag::default(),
        SharedOutput::default(),
    )
    .run()
    .expect("the actor runs");
    files(dir.path())
}

#[test]
fn the_same_seeds_write_the_same_cloning_bytes() {
    let first = cloning_run();
    assert!(!first.is_empty());
    assert_eq!(first, cloning_run());
}

#[test]
fn the_same_seeds_and_answers_write_the_same_self_play_bytes() {
    let endpoint = serve(FakeService::default()).to_string();
    let first = self_play_run(&endpoint);
    assert!(!first.is_empty());
    assert_eq!(first, self_play_run(&endpoint));
}
