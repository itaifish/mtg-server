use std::collections::HashSet;

use super::metrics::{ALL_METRICS, REQUEST_DIMENSION_SETS, STAGE_DIMENSION_SETS};
use super::signals::Signal;

/// The CDK alarms and dashboard read these names, so a rename here must be
/// a deliberate change on both sides.
const EXPECTED_NAMES: [&str; 7] = [
    "Requests",
    "Faults",
    "Latency",
    "VersionConflictRetries",
    "UnimplementedHits",
    "DatabaseErrors",
    "ActiveGames",
];

/// The units CloudWatch accepts that these metrics use.
const ALLOWED_UNITS: [&str; 2] = ["Count", "Milliseconds"];

/// CloudWatch rejects an EMF dimension set with more keys than this.
const MAX_DIMENSIONS_PER_SET: usize = 30;

#[test]
fn metric_names_are_the_ones_the_infra_reads() {
    let names: Vec<&str> = ALL_METRICS.iter().map(|metric| metric.name).collect();
    assert_eq!(names, EXPECTED_NAMES);
}

#[test]
fn metric_names_are_unique() {
    let names: HashSet<&str> = ALL_METRICS.iter().map(|metric| metric.name).collect();
    assert_eq!(names.len(), ALL_METRICS.len());
}

#[test]
fn every_metric_has_a_cloudwatch_unit() {
    for metric in ALL_METRICS {
        assert!(
            ALLOWED_UNITS.contains(&metric.unit),
            "{} has unit {}",
            metric.name,
            metric.unit
        );
    }
}

#[test]
fn every_signal_has_a_listed_metric() {
    for signal in Signal::ALL {
        assert!(ALL_METRICS.contains(&signal.metric()), "{signal:?}");
    }
}

#[test]
fn signals_map_to_distinct_metrics() {
    let metrics: HashSet<&str> = Signal::ALL.iter().map(|s| s.metric().name).collect();
    assert_eq!(metrics.len(), Signal::ALL.len());
}

#[test]
fn dimension_sets_fit_cloudwatch_limits() {
    for set in REQUEST_DIMENSION_SETS.iter().chain(STAGE_DIMENSION_SETS) {
        assert!(!set.is_empty());
        assert!(set.len() <= MAX_DIMENSIONS_PER_SET);
    }
}
