use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use serde_json::Value;
use tracing::field::Empty;
use tracing::{info, info_span, subscriber};
use tracing_subscriber::fmt;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry;

use super::json_format::{JsonEventFormat, JsonFields};
use super::redact::REDACTED;

#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Buffer {
    fn lines(&self) -> Vec<Value> {
        String::from_utf8(self.0.lock().unwrap().clone())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

/// Runs `log` under the JSON formatter and returns the lines it wrote.
fn capture(log: impl FnOnce()) -> Vec<Value> {
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let layer = fmt::layer()
        .fmt_fields(JsonFields)
        .event_format(JsonEventFormat)
        .with_writer(move || writer.clone());
    subscriber::with_default(registry().with(layer), log);
    buffer.lines()
}

#[test]
fn an_event_is_one_json_object_with_level_target_and_message() {
    let lines = capture(|| info!(player_id = "p1", count = 3, "player joined"));

    assert_eq!(lines.len(), 1);
    let line = &lines[0];
    assert_eq!(line["level"], "INFO");
    assert_eq!(line["message"], "player joined");
    assert_eq!(line["player_id"], "p1");
    assert_eq!(line["count"], 3);
    assert!(line["target"].as_str().unwrap().starts_with("mtg_server"));
    assert!(line["timestamp"].is_string());
}

#[test]
fn span_fields_appear_on_every_event_inside_the_span() {
    let lines = capture(|| {
        let span = info_span!("request", request_id = "r1", game_id = "g1");
        let _entered = span.enter();
        info!("first");
        info!("second");
    });

    assert_eq!(lines.len(), 2);
    for line in lines {
        assert_eq!(line["request_id"], "r1");
        assert_eq!(line["game_id"], "g1");
    }
}

#[test]
fn fields_recorded_on_a_span_later_are_merged() {
    let lines = capture(|| {
        let span = info_span!("request", request_id = "r1", game_id = Empty);
        span.record("game_id", "g2");
        let _entered = span.enter();
        info!("inside");
    });

    assert_eq!(lines[0]["request_id"], "r1");
    assert_eq!(lines[0]["game_id"], "g2");
}

#[test]
fn sensitive_event_and_span_fields_are_redacted() {
    let lines = capture(|| {
        let span = info_span!("request", player_token = "secret-span-token");
        let _entered = span.enter();
        info!(token = "secret-token", card_name = "Blood Moon", "action");
    });

    let line = &lines[0];
    assert_eq!(line["player_token"], REDACTED);
    assert_eq!(line["token"], REDACTED);
    assert_eq!(line["card_name"], REDACTED);
    let text = line.to_string();
    for secret in ["secret-span-token", "secret-token", "Blood Moon"] {
        assert!(!text.contains(secret), "{secret} leaked into {text}");
    }
}
