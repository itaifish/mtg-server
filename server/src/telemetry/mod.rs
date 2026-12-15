use std::env;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::time::interval;
use tracing::Level;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{fmt, EnvFilter, Layer};

use self::active_games::ActiveGames;
use self::emf::{MetricRecord, MetricsSink, StdoutSink};
use self::json_format::{JsonEventFormat, JsonFields};
use self::metrics::{ACTIVE_GAMES, STAGE_DIMENSION, STAGE_DIMENSION_SETS};
use self::request_layer::RequestOutcome;
use self::signals::SignalLayer;

pub use self::request_layer::TelemetryLayer;

mod active_games;
mod emf;
mod game_id;
mod json_format;
mod metrics;
mod redact;
mod request_layer;
mod signals;

/// Set by the ECS task definition in `infra/lib/infra-stack.ts`.
const STAGE_ENV_VAR: &str = "STAGE";
const LOCAL_STAGE: &str = "local";
const ACTIVE_GAMES_REPORT_INTERVAL: Duration = Duration::from_secs(60);
/// The signal messages are logged at info level by this crate.
const SIGNAL_TARGET: &str = env!("CARGO_CRATE_NAME");

/// Emits the server's CloudWatch metrics.
pub struct Telemetry {
    stage: String,
    sink: Arc<dyn MetricsSink>,
    active_games: ActiveGames,
}

impl Telemetry {
    pub fn new(stage: String, sink: Arc<dyn MetricsSink>) -> Arc<Self> {
        Arc::new(Self {
            stage,
            sink,
            active_games: ActiveGames::default(),
        })
    }

    fn record_request(&self, outcome: &RequestOutcome, now: Instant) {
        outcome.metric_record(&self.stage).emit(self.sink.as_ref());
        if let Some(game_id) = outcome.game_id.filter(|_| outcome.status.is_success()) {
            self.active_games.touch(game_id, now);
        }
    }

    fn report_active_games_once(&self, now: Instant) {
        let count = self.active_games.count(now);
        MetricRecord::new(STAGE_DIMENSION_SETS)
            .dimension(STAGE_DIMENSION, self.stage.clone())
            .value(ACTIVE_GAMES, count as f64)
            .emit(self.sink.as_ref());
    }

    /// Emits the active game count once a minute, forever.
    pub async fn report_active_games(self: Arc<Self>) {
        let mut ticks = interval(ACTIVE_GAMES_REPORT_INTERVAL);
        loop {
            ticks.tick().await;
            self.report_active_games_once(Instant::now());
        }
    }
}

/// Installs the JSON log subscriber and returns the metrics emitter. Logs
/// follow `RUST_LOG`. Signals are read at info level whatever `RUST_LOG`
/// says, so a quieter log level still counts every one.
pub fn init() -> Arc<Telemetry> {
    let stage = env::var(STAGE_ENV_VAR).unwrap_or_else(|_| LOCAL_STAGE.into());
    let sink: Arc<dyn MetricsSink> = Arc::new(StdoutSink);

    let logs = fmt::layer()
        .fmt_fields(JsonFields)
        .event_format(JsonEventFormat)
        .with_filter(EnvFilter::from_default_env());
    let signals = SignalLayer::new(sink.clone(), stage.clone())
        .with_filter(Targets::new().with_target(SIGNAL_TARGET, Level::INFO));
    tracing_subscriber::registry()
        .with(logs)
        .with(signals)
        .init();

    Telemetry::new(stage, sink)
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests_active_games;
#[cfg(test)]
mod tests_emf;
#[cfg(test)]
mod tests_game_id;
#[cfg(test)]
mod tests_json_format;
#[cfg(test)]
mod tests_metrics;
#[cfg(test)]
mod tests_redact;
#[cfg(test)]
mod tests_request_layer;
#[cfg(test)]
mod tests_signals;
