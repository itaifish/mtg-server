use mtg_bot::policy::remote::RemotePolicy;
use mtg_bot::policy::NoNetwork;
use mtg_bot::schedule::ActorMode;
use mtg_bot::spot::StopFlag;
use mtg_bots_contract::episode::Opponent;
use mtg_bots_contract::vocab::Mode;
use tempfile::TempDir;

use crate::support::{
    actor, checkpoint, dir_store, files, python, serve, settings, shard_episodes, FakeService,
    SharedOutput,
};

const GAMES: u64 = 6;
const IN_FLIGHT: usize = 3;
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;
const PAST_SHARE: f64 = 0.2;

/// Reads every shard under the directory in argv[1] with the Python
/// contract reader and the learner's shard key parser, and prints the
/// episode count.
const PYTHON_READER: &str = r#"
import sys
from pathlib import Path
from mtg_contract.shard import ShardReader
root = Path(sys.argv[1])
episodes = 0
for path in sorted(root.rglob("*.arrows")):
    with path.open("rb") as source:
        reader = ShardReader(source)
        assert reader.metadata.mode == "selfplay", reader.metadata.mode
        episodes += sum(1 for _ in reader)
print(episodes)
"#;

#[test]
fn a_self_play_actor_writes_both_seats_of_every_game_through_the_inference_service() {
    let service = FakeService::default();
    let endpoint = serve(service.clone()).to_string();
    let policy = RemotePolicy::connect(&endpoint, MAX_MESSAGE_BYTES).expect("the actor connects");
    let dir = TempDir::new().expect("a temporary directory");
    let output = SharedOutput::default();
    let summary = actor(
        ActorMode::SelfPlay {
            past_share: PAST_SHARE,
        },
        policy,
        Some(checkpoint(1)),
        dir_store(dir.path()),
        settings(IN_FLIGHT, GAMES),
        StopFlag::default(),
        output.clone(),
    )
    .run()
    .expect("the actor runs");
    assert_eq!(summary.games_finished, GAMES, "{summary:?}");
    assert!(summary.failures.is_empty(), "{summary:?}");

    let shards = shard_episodes(dir.path());
    let episodes: Vec<_> = shards.iter().flat_map(|(_, episodes)| episodes).collect();
    assert_eq!(episodes.len() as u64, 2 * GAMES);
    assert_eq!(summary.episodes, 2 * GAMES);
    for (metadata, _) in &shards {
        assert_eq!(metadata.mode, Mode::SelfPlay);
    }
    for episode in &episodes {
        assert_eq!(episode.policy_version(), Some(1));
        assert_eq!(episode.game().opponent, Opponent::Checkpoint(checkpoint(1)));
    }

    let calls = service.calls.lock().expect("not poisoned").clone();
    assert!(
        calls.iter().any(|(_, rows)| *rows > 1),
        "the actor batched pending decisions: {calls:?}"
    );
    assert!(calls.iter().all(|(id, _)| *id == checkpoint(1).to_string()));

    let episode_logs = files(dir.path())
        .into_iter()
        .filter(|(path, _)| path.contains("/episodes/") && path.ends_with(".zst"))
        .count();
    assert_eq!(episode_logs, shards.len(), "one episode log per shard");

    let printed = python(
        "bots/contract/python",
        PYTHON_READER,
        &[&dir.path().display().to_string()],
    );
    assert_eq!(printed.trim(), (2 * GAMES).to_string());

    let metrics = String::from_utf8(output.0.lock().expect("not poisoned").clone())
        .expect("the metrics are UTF-8");
    assert!(metrics.contains("\"MtgBots\""), "{metrics}");
    assert!(metrics.contains("\"EncoderOverflows\""), "{metrics}");
    assert!(metrics.contains("\"EnvFault\""), "{metrics}");
}

#[test]
fn shard_keys_follow_the_layout_the_learner_lists() {
    let dir = TempDir::new().expect("a temporary directory");
    let summary = actor(
        ActorMode::BehaviorCloning,
        NoNetwork,
        None,
        dir_store(dir.path()),
        settings(2, 2),
        StopFlag::default(),
        SharedOutput::default(),
    )
    .run()
    .expect("the actor runs");
    assert_eq!(summary.games_finished, 2, "{summary:?}");
    let keys: Vec<String> = files(dir.path())
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| path.ends_with(".arrows"))
        .collect();
    assert!(!keys.is_empty());
    for key in keys {
        let prefix = "runs/test-run/shards/2026/12/19/actor-0-";
        assert!(key.starts_with(prefix), "{key}");
        let sequence = key[prefix.len()..].trim_end_matches(".arrows");
        assert!(sequence.bytes().all(|byte| byte.is_ascii_digit()), "{key}");
        assert!(!sequence.starts_with('0'), "{key}");
    }
}
