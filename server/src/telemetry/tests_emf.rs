use serde_json::json;

use super::emf::MetricRecord;
use super::metrics::{
    LATENCY, NAMESPACE, OPERATION_DIMENSION, REQUESTS, REQUEST_DIMENSION_SETS, STAGE_DIMENSION,
};

const TIMESTAMP: u64 = 1_700_000_000_000;

fn record() -> MetricRecord {
    MetricRecord::new(REQUEST_DIMENSION_SETS)
        .dimension(STAGE_DIMENSION, "beta")
        .dimension(OPERATION_DIMENSION, "Ping")
        .property("RequestId", "abc")
        .value(REQUESTS, 1.0)
        .value(LATENCY, 2.5)
}

#[test]
fn the_metadata_names_the_namespace_dimensions_and_metrics() {
    let line = record().to_json(TIMESTAMP);

    assert_eq!(
        line["_aws"],
        json!({
            "Timestamp": TIMESTAMP,
            "CloudWatchMetrics": [{
                "Namespace": NAMESPACE,
                "Dimensions": [["Stage"], ["Stage", "Operation"], ["Stage", "Operation", "Status"]],
                "Metrics": [
                    { "Name": "Requests", "Unit": "Count" },
                    { "Name": "Latency", "Unit": "Milliseconds" },
                ],
            }],
        })
    );
}

#[test]
fn values_dimensions_and_properties_are_top_level_members() {
    let line = record().to_json(TIMESTAMP);

    assert_eq!(line["Stage"], "beta");
    assert_eq!(line["Operation"], "Ping");
    assert_eq!(line["RequestId"], "abc");
    assert_eq!(line["Requests"], 1.0);
    assert_eq!(line["Latency"], 2.5);
}
