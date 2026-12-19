use std::time::Duration;

use mtg_bot::game::Failure;
use mtg_bot::metrics::{names, ActorMetrics};

const WINDOW: Duration = Duration::from_secs(10);
const TIMESTAMP_MS: u64 = 1_800_000_000_000;

#[test]
fn a_record_is_embedded_metric_format_in_the_mtgbots_namespace() {
    let mut metrics = ActorMetrics::default();
    metrics.game_finished(100, false);
    metrics.game_finished(300, true);
    metrics.game_failed(Failure::EncoderOverflow);
    metrics.game_failed(Failure::EnvFault);
    metrics.game_failed(Failure::EnvFault);
    metrics.policy_called(4, Duration::from_millis(5));
    metrics.shard_closed(2, 1_000);
    let record = metrics.take(WINDOW, TIMESTAMP_MS);

    let directive = &record["_aws"]["CloudWatchMetrics"][0];
    assert_eq!(directive["Namespace"], names::NAMESPACE);
    assert_eq!(record["_aws"]["Timestamp"], TIMESTAMP_MS);
    let declared: Vec<&str> = directive["Metrics"]
        .as_array()
        .expect("a metric list")
        .iter()
        .map(|metric| metric["Name"].as_str().expect("a name"))
        .collect();
    for name in &declared {
        assert!(record.get(*name).is_some(), "{name} has a value");
    }
    assert_eq!(record[names::GAMES_PER_SECOND], 0.2);
    assert_eq!(record[names::DECISIONS_PER_SECOND], 40.0);
    assert_eq!(record[names::TIMEOUT_RATE], 0.5);
    assert_eq!(record[names::ENCODER_OVERFLOWS], 1);
    assert_eq!(record[names::ENV_FAULTS], 2);
    assert_eq!(record[names::TRAJECTORY_BYTES], 1_000);
    assert!(
        record[names::INFERENCE_LATENCY_P99]
            .as_f64()
            .expect("a number")
            >= 5.0
    );
}

#[test]
fn a_record_starts_the_counts_again() {
    let mut metrics = ActorMetrics::default();
    metrics.game_failed(Failure::BcUnmappable);
    let _first = metrics.take(WINDOW, TIMESTAMP_MS);
    let second = metrics.take(WINDOW, TIMESTAMP_MS);
    assert_eq!(second[names::BC_UNMAPPABLE], 0);
}
