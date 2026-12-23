//! Service metrics: rows waiting for a batch, batch sizes, request latency
//! and checkpoint and session events. The service prints them as CloudWatch embedded
//! metric format lines on stdout.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use hdrhistogram::Histogram;
use serde_json::{json, Value};

/// The metric names and the CloudWatch namespace.
pub mod names {
    pub const NAMESPACE: &str = "MtgBots";
    pub const QUEUE_DEPTH: &str = "InferenceQueueDepth";
    pub const BATCH_SIZE: &str = "InferenceBatchSize";
    pub const LATENCY_P50: &str = "InferenceLatencyP50";
    pub const LATENCY_P99: &str = "InferenceLatencyP99";
    /// From the moment the service reads a request to its reply. Unlike
    /// `InferenceLatencyP99`, which starts when the request reaches the
    /// batcher, this includes the wait for a checkpoint to load.
    pub const REQUEST_LATENCY_P50: &str = "InferenceRequestLatencyP50";
    pub const REQUEST_LATENCY_P99: &str = "InferenceRequestLatencyP99";
    pub const ROWS: &str = "InferenceRows";
    pub const PARITY_FAILURES: &str = "ParityFailures";
    pub const LOAD_FAILURES: &str = "CheckpointLoadFailures";
    pub const SWAPS: &str = "CheckpointSwaps";
    pub const SWAP_SECONDS: &str = "CheckpointSwapSeconds";
    /// Sessions loaded and evicted in the reporting window, and the longest
    /// load in it.
    pub const SESSION_LOADS: &str = "SessionLoads";
    pub const SESSION_EVICTIONS: &str = "SessionEvictions";
    pub const SESSION_LOAD_SECONDS: &str = "SessionLoadSeconds";
    /// 1 while `latest.json` names a checkpoint that failed its checks.
    pub const LATEST_REJECTED: &str = "LatestCheckpointRejected";
}

mod units {
    pub const COUNT: &str = "Count";
    pub const MILLISECONDS: &str = "Milliseconds";
    pub const SECONDS: &str = "Seconds";
}

const MEDIAN: f64 = 50.0;
const P99: f64 = 99.0;
const MICROS_PER_MILLI: f64 = 1_000.0;
/// Three significant digits keep a percentile within 0.1% of the truth.
const HISTOGRAM_DIGITS: u8 = 3;
/// Larger values record as the largest. One minute is far past any
/// latency the service should see, and no batch holds a million rows.
const MAX_LATENCY_US: u64 = 60_000_000;
const MAX_BATCH_ROWS: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Snapshot {
    pub queue_rows: u64,
    pub batches: u64,
    pub rows: u64,
    pub batch_p50: u64,
    pub batch_max: u64,
    pub requests: u64,
    pub latency_p50_ms: f64,
    pub latency_p99_ms: f64,
    pub request_p50_ms: f64,
    pub request_p99_ms: f64,
    pub session_loads: u64,
    pub session_evictions: u64,
    pub longest_load_seconds: f64,
    pub parity_failures: u64,
    pub load_failures: u64,
    pub swaps: u64,
    pub last_swap_seconds: f64,
    pub latest_rejected: bool,
}

struct Window {
    batch_rows: Histogram<u64>,
    latency_us: Histogram<u64>,
    request_us: Histogram<u64>,
    last_swap: Duration,
    loads: u64,
    evictions: u64,
    longest_load: Duration,
}

impl Window {
    fn new() -> Self {
        let histogram = |high| {
            Histogram::new_with_bounds(1, high, HISTOGRAM_DIGITS)
                .expect("the bounds and three significant digits are valid")
        };
        Self {
            batch_rows: histogram(MAX_BATCH_ROWS),
            latency_us: histogram(MAX_LATENCY_US),
            request_us: histogram(MAX_LATENCY_US),
            last_swap: Duration::ZERO,
            loads: 0,
            evictions: 0,
            longest_load: Duration::ZERO,
        }
    }
}

pub struct Metrics {
    queue_rows: AtomicU64,
    parity_failures: AtomicU64,
    load_failures: AtomicU64,
    swaps: AtomicU64,
    latest_rejected: AtomicBool,
    window: Mutex<Window>,
}

impl Default for Metrics {
    fn default() -> Self {
        Self {
            queue_rows: AtomicU64::new(0),
            parity_failures: AtomicU64::new(0),
            load_failures: AtomicU64::new(0),
            swaps: AtomicU64::new(0),
            latest_rejected: AtomicBool::new(false),
            window: Mutex::new(Window::new()),
        }
    }
}

fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

fn millis_at(histogram: &Histogram<u64>, percentile: f64) -> f64 {
    histogram.value_at_percentile(percentile) as f64 / MICROS_PER_MILLI
}

impl Metrics {
    fn window(&self) -> MutexGuard<'_, Window> {
        self.window.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn enqueued(&self, rows: usize) {
        self.queue_rows.fetch_add(count(rows), Ordering::Relaxed);
    }

    /// Rows that left the queue without running, because the session
    /// stopped.
    pub fn dropped(&self, rows: usize) {
        self.queue_rows.fetch_sub(count(rows), Ordering::Relaxed);
    }

    pub fn batch_started(&self, rows: usize) {
        self.dropped(rows);
        self.window().batch_rows.saturating_record(count(rows));
    }

    /// The time a request spent in the batcher.
    pub fn request_done(&self, latency: Duration) {
        self.window().latency_us.saturating_record(micros(latency));
    }

    /// The time from reading a request to its reply.
    pub fn request_served(&self, latency: Duration) {
        self.window().request_us.saturating_record(micros(latency));
    }

    pub fn session_loaded(&self, took: Duration) {
        let mut window = self.window();
        window.loads += 1;
        window.longest_load = window.longest_load.max(took);
    }

    pub fn sessions_evicted(&self, sessions: usize) {
        self.window().evictions += count(sessions);
    }

    pub fn parity_failed(&self) {
        self.parity_failures.fetch_add(1, Ordering::Relaxed);
    }

    pub fn load_failed(&self) {
        self.load_failures.fetch_add(1, Ordering::Relaxed);
    }

    pub fn swapped(&self, took: Duration) {
        self.swaps.fetch_add(1, Ordering::Relaxed);
        self.window().last_swap = took;
    }

    pub fn set_latest_rejected(&self, rejected: bool) {
        self.latest_rejected.store(rejected, Ordering::Relaxed);
    }

    fn read(&self, window: &Window) -> Snapshot {
        let batches = &window.batch_rows;
        Snapshot {
            queue_rows: self.queue_rows.load(Ordering::Relaxed),
            batches: batches.len(),
            rows: batches
                .iter_recorded()
                .map(|value| value.value_iterated_to() * value.count_at_value())
                .sum(),
            batch_p50: batches.value_at_percentile(MEDIAN),
            batch_max: batches.max(),
            requests: window.latency_us.len(),
            latency_p50_ms: millis_at(&window.latency_us, MEDIAN),
            latency_p99_ms: millis_at(&window.latency_us, P99),
            request_p50_ms: millis_at(&window.request_us, MEDIAN),
            request_p99_ms: millis_at(&window.request_us, P99),
            session_loads: window.loads,
            session_evictions: window.evictions,
            longest_load_seconds: window.longest_load.as_secs_f64(),
            parity_failures: self.parity_failures.load(Ordering::Relaxed),
            load_failures: self.load_failures.load(Ordering::Relaxed),
            swaps: self.swaps.load(Ordering::Relaxed),
            last_swap_seconds: window.last_swap.as_secs_f64(),
            latest_rejected: self.latest_rejected.load(Ordering::Relaxed),
        }
    }

    /// The counters and the histograms since the last `take`.
    pub fn snapshot(&self) -> Snapshot {
        self.read(&self.window())
    }

    /// The snapshot, after which the histograms start empty. The counters
    /// keep counting.
    pub fn take(&self) -> Snapshot {
        let mut window = self.window();
        let snapshot = self.read(&window);
        *window = Window::new();
        snapshot
    }
}

/// One CloudWatch embedded metric format record.
pub fn emf(snapshot: &Snapshot, timestamp_ms: u64) -> Value {
    let metrics: [(&str, &str, Value); 15] = [
        (names::QUEUE_DEPTH, units::COUNT, json!(snapshot.queue_rows)),
        (names::BATCH_SIZE, units::COUNT, json!(snapshot.batch_p50)),
        (
            names::LATENCY_P50,
            units::MILLISECONDS,
            json!(snapshot.latency_p50_ms),
        ),
        (
            names::LATENCY_P99,
            units::MILLISECONDS,
            json!(snapshot.latency_p99_ms),
        ),
        (
            names::REQUEST_LATENCY_P50,
            units::MILLISECONDS,
            json!(snapshot.request_p50_ms),
        ),
        (
            names::REQUEST_LATENCY_P99,
            units::MILLISECONDS,
            json!(snapshot.request_p99_ms),
        ),
        (names::ROWS, units::COUNT, json!(snapshot.rows)),
        (
            names::PARITY_FAILURES,
            units::COUNT,
            json!(snapshot.parity_failures),
        ),
        (
            names::LOAD_FAILURES,
            units::COUNT,
            json!(snapshot.load_failures),
        ),
        (names::SWAPS, units::COUNT, json!(snapshot.swaps)),
        (
            names::SWAP_SECONDS,
            units::SECONDS,
            json!(snapshot.last_swap_seconds),
        ),
        (
            names::SESSION_LOADS,
            units::COUNT,
            json!(snapshot.session_loads),
        ),
        (
            names::SESSION_EVICTIONS,
            units::COUNT,
            json!(snapshot.session_evictions),
        ),
        (
            names::SESSION_LOAD_SECONDS,
            units::SECONDS,
            json!(snapshot.longest_load_seconds),
        ),
        (
            names::LATEST_REJECTED,
            units::COUNT,
            json!(u8::from(snapshot.latest_rejected)),
        ),
    ];
    let definitions: Vec<Value> = metrics
        .iter()
        .map(|(name, unit, _)| json!({ "Name": name, "Unit": unit }))
        .collect();
    let mut record = json!({
        "_aws": {
            "Timestamp": timestamp_ms,
            "CloudWatchMetrics": [{
                "Namespace": names::NAMESPACE,
                "Dimensions": [[]],
                "Metrics": definitions,
            }],
        },
    });
    for (name, _, value) in metrics {
        record[name] = value;
    }
    record
}
