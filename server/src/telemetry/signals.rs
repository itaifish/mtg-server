use std::cell::Cell;
use std::fmt::Debug;
use std::future::Future;
use std::sync::Arc;

use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

use super::emf::{MetricRecord, MetricsSink};
use super::metrics::{
    Metric, DATABASE_ERRORS, STAGE_DIMENSION, STAGE_DIMENSION_SETS, UNIMPLEMENTED_HITS,
    VERSION_CONFLICT_RETRIES,
};

const MESSAGE_FIELD: &str = "message";

/// Something worth counting that happens inside a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    VersionConflictRetry,
    Unimplemented,
    DatabaseError,
}

impl Signal {
    pub const ALL: [Signal; 3] = [
        Signal::VersionConflictRetry,
        Signal::Unimplemented,
        Signal::DatabaseError,
    ];

    pub fn metric(self) -> Metric {
        match self {
            Signal::VersionConflictRetry => VERSION_CONFLICT_RETRIES,
            Signal::Unimplemented => UNIMPLEMENTED_HITS,
            Signal::DatabaseError => DATABASE_ERRORS,
        }
    }

    pub fn from_message(message: &str) -> Option<Self> {
        SIGNAL_MESSAGES
            .iter()
            .find(|(prefix, _)| message.starts_with(prefix))
            .map(|(_, signal)| *signal)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The log messages that mark each signal, matched by prefix. The code that
/// logs them is in `handler_helpers.rs` and `db.rs`, and a test checks that
/// each message is still there.
pub const SIGNAL_MESSAGES: [(&str, Signal); 4] = [
    (
        "game changed during the request, retrying",
        Signal::VersionConflictRetry,
    ),
    (
        "action reached an unimplemented path",
        Signal::Unimplemented,
    ),
    ("store error", Signal::DatabaseError),
    ("postgres connection error", Signal::DatabaseError),
];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SignalCounts([u32; Signal::ALL.len()]);

impl SignalCounts {
    pub fn get(&self, signal: Signal) -> u32 {
        self.0[signal.index()]
    }

    fn add(&mut self, signal: Signal) {
        self.0[signal.index()] += 1;
    }

    pub fn metric_values(&self) -> impl Iterator<Item = (Metric, u32)> + '_ {
        Signal::ALL
            .into_iter()
            .map(|signal| (signal.metric(), self.get(signal)))
    }
}

tokio::task_local! {
    static REQUEST_SIGNALS: Cell<SignalCounts>;
}

/// Runs `future` and counts the signals logged while it runs.
pub async fn collect<F: Future>(future: F) -> (F::Output, SignalCounts) {
    REQUEST_SIGNALS
        .scope(Cell::new(SignalCounts::default()), async {
            let output = future.await;
            (output, REQUEST_SIGNALS.with(Cell::get))
        })
        .await
}

/// Counts signals into the request they happen in. A signal outside any
/// request, such as a dropped database connection, becomes a separate EMF
/// line.
pub struct SignalLayer {
    sink: Arc<dyn MetricsSink>,
    stage: String,
}

impl SignalLayer {
    pub fn new(sink: Arc<dyn MetricsSink>, stage: String) -> Self {
        Self { sink, stage }
    }
}

impl<S: Subscriber> Layer<S> for SignalLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut visitor = MessageVisitor::default();
        event.record(&mut visitor);
        let Some(signal) = visitor.message.as_deref().and_then(Signal::from_message) else {
            return;
        };
        let in_request = REQUEST_SIGNALS
            .try_with(|counts| {
                let mut updated = counts.get();
                updated.add(signal);
                counts.set(updated);
            })
            .is_ok();
        if !in_request {
            MetricRecord::new(STAGE_DIMENSION_SETS)
                .dimension(STAGE_DIMENSION, self.stage.clone())
                .value(signal.metric(), 1.0)
                .emit(self.sink.as_ref());
        }
    }
}

#[derive(Default)]
struct MessageVisitor {
    message: Option<String>,
}

impl Visit for MessageVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == MESSAGE_FIELD {
            self.message = Some(value.into());
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        if field.name() == MESSAGE_FIELD {
            self.message = Some(format!("{value:?}"));
        }
    }
}
