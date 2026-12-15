use std::io::{self, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::metrics::{Metric, NAMESPACE};

/// The key that marks a log line as CloudWatch Embedded Metric Format.
/// CloudWatch Logs turns each such line into metric data points.
const EMF_ROOT_KEY: &str = "_aws";

/// Where finished EMF lines go.
pub trait MetricsSink: Send + Sync {
    fn emit(&self, line: String);
}

/// Writes each EMF line to stdout, which ECS ships to CloudWatch Logs. An
/// EMF line must be a top-level JSON object, so it cannot go through the
/// tracing formatter.
pub struct StdoutSink;

impl MetricsSink for StdoutSink {
    fn emit(&self, line: String) {
        let mut stdout = io::stdout().lock();
        // A closed stdout leaves nowhere to report the failure.
        let _ = writeln!(stdout, "{line}");
    }
}

/// One EMF log line: dimension values, metric values and searchable
/// properties that are not dimensions.
#[derive(Debug, Clone)]
pub struct MetricRecord {
    dimension_sets: &'static [&'static [&'static str]],
    dimensions: Vec<(&'static str, String)>,
    values: Vec<(Metric, f64)>,
    properties: Vec<(&'static str, String)>,
}

impl MetricRecord {
    pub fn new(dimension_sets: &'static [&'static [&'static str]]) -> Self {
        Self {
            dimension_sets,
            dimensions: Vec::new(),
            values: Vec::new(),
            properties: Vec::new(),
        }
    }

    pub fn dimension(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.dimensions.push((name, value.into()));
        self
    }

    pub fn value(mut self, metric: Metric, value: f64) -> Self {
        self.values.push((metric, value));
        self
    }

    pub fn property(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.properties.push((name, value.into()));
        self
    }

    pub fn to_json(&self, timestamp_millis: u64) -> Value {
        let mut root = Map::new();
        for (name, value) in self.properties.iter().chain(&self.dimensions) {
            root.insert((*name).into(), Value::String(value.clone()));
        }
        for (metric, value) in &self.values {
            root.insert(metric.name.into(), json!(value));
        }
        let metrics: Vec<Value> = self
            .values
            .iter()
            .map(|(metric, _)| json!({ "Name": metric.name, "Unit": metric.unit }))
            .collect();
        root.insert(
            EMF_ROOT_KEY.into(),
            json!({
                "Timestamp": timestamp_millis,
                "CloudWatchMetrics": [{
                    "Namespace": NAMESPACE,
                    "Dimensions": self.dimension_sets,
                    "Metrics": metrics,
                }],
            }),
        );
        Value::Object(root)
    }

    pub fn emit(&self, sink: &dyn MetricsSink) {
        sink.emit(self.to_json(now_millis()).to_string());
    }
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}
