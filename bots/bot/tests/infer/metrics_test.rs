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

#[test]
fn the_window_counts_session_loads_and_evictions_and_the_request_latency() {
    let metrics = Metrics::default();
    metrics.session_loaded(Duration::from_millis(250));
    metrics.session_loaded(Duration::from_millis(900));
    metrics.sessions_evicted(2);
    metrics.request_served(Duration::from_millis(40));
    metrics.request_done(Duration::from_millis(3));
    let first = metrics.take();
    assert_eq!((first.session_loads, first.session_evictions), (2, 2));
    assert!((first.longest_load_seconds - 0.9).abs() < 1e-9, "{first:?}");
    assert!((first.request_p99_ms - 40.0).abs() < 0.1, "{first:?}");
    assert!((first.latency_p99_ms - 3.0).abs() < 0.01, "{first:?}");
    let second = metrics.take();
    assert_eq!((second.session_loads, second.session_evictions), (0, 0));
    assert_eq!(second.longest_load_seconds, 0.0);
    let record = emf(&first, 1_000);
    assert_eq!(record[names::SESSION_LOADS], 2);
    assert_eq!(record[names::SESSION_EVICTIONS], 2);
    assert_eq!(record[names::SESSION_LOAD_SECONDS], 0.9);
}
