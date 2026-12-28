use std::time::Duration;

use aws_config::{BehaviorVersion, Region, SdkConfig};
use aws_sdk_s3::config::{Credentials, SharedCredentialsProvider};
use mtg_bot::catalog::{Catalog, StoreCatalog};
use mtg_bot::game::{FinishedGame, Game, GameSpec, SeatPlan};
use mtg_bot::players::{BotKind, Player};
use mtg_bot::seeds::episode_id;
use mtg_bot::shard::{ShardLimits, ShardSink};
use mtg_bot::store::{runtime, ObjectStore, S3Store, DATA_TAG_KEY};
use mtg_bots_contract::shard::ShardReader;
use mtg_bots_contract::vocab::Mode;
use mtg_engine::soak::{Deck, Matchup};
use zstd::decode_all;

use crate::support::{checkpoint, clock, metadata, short_games, FakeS3, RUN_ID};

const BUCKET: &str = "mtg-bots-test";
const REGION: &str = "us-east-2";
const TAGGING_HEADER: &str = "x-amz-tagging";

fn store(endpoint: &str) -> S3Store {
    let config = SdkConfig::builder()
        .region(Region::new(REGION))
        .credentials_provider(SharedCredentialsProvider::new(Credentials::new(
            "test", "test", None, None, "test",
        )))
        .behavior_version(BehaviorVersion::latest())
        .build();
    S3Store::with_config(
        runtime().expect("a runtime"),
        &config,
        BUCKET,
        Some(endpoint),
    )
}

fn cloning_game() -> FinishedGame {
    let plan = SeatPlan {
        player: Player::Bot(BotKind::Purposeful),
        record: true,
    };
    let spec = GameSpec {
        matchup: Matchup {
            first: Deck::EsperGoryos,
            second: Deck::RubyStorm,
        },
        game_seed: 7,
        episode_id: episode_id(0, &[b"upload"]),
        seats: [plan.clone(), plan],
        scenario: None,
    };
    let mut game = Game::new(spec, &short_games()).expect("the game starts");
    game.advance().expect("the bots play");
    game.finish().expect("the game finishes")
}

#[test]
fn every_put_carries_the_data_tag_the_actor_role_requires() {
    let fake = FakeS3::default();
    let endpoint = fake.start();
    let mut sink = ShardSink::new(
        metadata(Mode::BehaviorCloning),
        Box::new(store(&endpoint)),
        Box::new(clock()),
        ShardLimits {
            max_episodes: 100,
            max_age: Duration::from_secs(3600),
        },
    );
    let game = cloning_game();
    assert!(sink.add(&game).expect("the game is added").is_none());
    let closed = sink
        .flush()
        .expect("the shard is put")
        .expect("a shard was open");
    assert_eq!(closed.episodes, 2);

    let requests = fake.requests.lock().expect("not poisoned").clone();
    let puts: Vec<_> = requests
        .iter()
        .filter(|request| request.method == "PUT")
        .collect();
    assert_eq!(puts.len(), 2, "{requests:?}");
    let tag = |value: &str| format!("{DATA_TAG_KEY}={value}");
    for put in &puts {
        let tagging = put.headers.get(TAGGING_HEADER).cloned().unwrap_or_default();
        let path = &put.path;
        if path.contains("/shards/") {
            assert_eq!(tagging, tag("shard"), "{path}");
            assert!(path.starts_with(&format!("/{BUCKET}/runs/{RUN_ID}/shards/2026/12/19/")));
            let reader = ShardReader::new(put.body.as_slice()).expect("the shard opens");
            assert_eq!(reader.count(), 2);
        } else {
            assert!(path.contains("/episodes/"), "{path}");
            assert_eq!(tagging, tag("episode"), "{path}");
            let log = decode_all(put.body.as_slice()).expect("the log decompresses");
            let lines = String::from_utf8(log).expect("the log is UTF-8");
            assert_eq!(lines.lines().count(), 1);
            assert!(lines.contains("\"game_seed\":7"), "{lines}");
        }
    }
}

#[test]
fn the_catalog_reads_the_learner_pointers_from_the_bucket() {
    let fake = FakeS3::default();
    let endpoint = fake.start();
    let mut catalog = StoreCatalog::new(Box::new(store(&endpoint)), RUN_ID, Duration::ZERO);
    let empty = catalog
        .checkpoints()
        .expect("an empty bucket reads")
        .clone();
    assert_eq!(empty.latest, None);
    assert!(empty.past.is_empty());

    let prefix = format!("/{BUCKET}/runs/{RUN_ID}/checkpoints");
    {
        let mut objects = fake.objects.lock().expect("not poisoned");
        objects.insert(
            format!("{prefix}/latest.json"),
            format!(
                r#"{{"checkpoint_id": "{}", "policy_version": 9}}"#,
                checkpoint(9)
            )
            .into_bytes(),
        );
        objects.insert(
            format!("{prefix}/past_pool.json"),
            format!(r#"{{"checkpoints": ["{}"]}}"#, checkpoint(4)).into_bytes(),
        );
    }
    let read = catalog.checkpoints().expect("the pointers read").clone();
    assert_eq!(read.latest, Some(checkpoint(9)));
    assert_eq!(read.past, vec![checkpoint(4)]);
}

#[test]
fn a_get_of_a_missing_key_is_none() {
    let fake = FakeS3::default();
    let endpoint = fake.start();
    assert_eq!(
        store(&endpoint)
            .get("runs/none.json")
            .expect("the get runs"),
        None
    );
}
