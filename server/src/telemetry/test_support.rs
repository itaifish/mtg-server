use std::sync::{Arc, Mutex};

use serde_json::Value;
use tracing::Subscriber;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry;

use super::emf::MetricsSink;
use super::signals::SignalLayer;
use super::Telemetry;

pub const TEST_STAGE: &str = "test";

#[derive(Default)]
pub struct CapturingSink {
    lines: Mutex<Vec<String>>,
}

impl CapturingSink {
    pub fn records(&self) -> Vec<Value> {
        self.lines
            .lock()
            .unwrap()
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

impl MetricsSink for CapturingSink {
    fn emit(&self, line: String) {
        self.lines.lock().unwrap().push(line);
    }
}

pub fn capturing_telemetry() -> (Arc<Telemetry>, Arc<CapturingSink>) {
    let sink = Arc::new(CapturingSink::default());
    (Telemetry::new(TEST_STAGE.into(), sink.clone()), sink)
}

pub fn signal_subscriber(sink: Arc<CapturingSink>) -> impl Subscriber {
    registry().with(SignalLayer::new(sink, TEST_STAGE.into()))
}
