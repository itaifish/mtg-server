use std::time::Duration;

use mtg_bot::infer::metrics::{emf, names, Metrics};

#[test]
fn the_snapshot_tracks_the_queue_batches_and_latency() {
    let metrics = Metrics::default();
    metrics.enqueued(10);
    metrics.enqueued(6);
    assert_eq!(metrics.snapshot().queue_rows, 16);
    metrics.batch_started(10);
    metrics.request_done(Duration::from_millis(4));
    let snapshot = metrics.snapshot();
    assert_eq!(snapshot.queue_rows, 6);
    assert_eq!(snapshot.batches, 1);
    assert_eq!(snapshot.rows, 10);
    assert_eq!(snapshot.requests, 1);
    assert!((snapshot.latency_p99_ms - 4.0).abs() < 0.01, "{snapshot:?}");
}

#[test]
fn take_empties_the_histograms_and_keeps_the_counters() {
    let metrics = Metrics::default();
    metrics.batch_started(0);
    metrics.parity_failed();
    metrics.swapped(Duration::from_millis(1500));
    let first = metrics.take();
    assert_eq!(
        (first.batches, first.parity_failures, first.swaps),
        (1, 1, 1)
    );
    assert_eq!(first.last_swap_seconds, 1.5);
    let second = metrics.take();
    assert_eq!(
        (second.batches, second.parity_failures, second.swaps),
        (0, 1, 1)
    );
}

#[test]
fn the_emf_record_declares_every_metric_it_carries() {
    let metrics = Metrics::default();
    metrics.enqueued(3);
    let record = emf(&metrics.snapshot(), 1_000);
    let declared = &record["_aws"]["CloudWatchMetrics"][0];
    assert_eq!(declared["Namespace"], names::NAMESPACE);
    let names: Vec<&str> = declared["Metrics"]
        .as_array()
        .expect("Metrics is a list")
        .iter()
        .map(|metric| metric["Name"].as_str().expect("a metric has a name"))
        .collect();
    for name in &names {
        assert!(record.get(name).is_some(), "{name} is declared but missing");
    }
    assert_eq!(record[names::QUEUE_DEPTH], 3);
}
