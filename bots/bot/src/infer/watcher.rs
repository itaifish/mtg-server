//! Polls `latest.json` and swaps the latest checkpoint when it changes.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::time::{interval, MissedTickBehavior};

use crate::infer::sessions::{Refresh, Sessions};

/// How often the watcher repeats that `latest.json` still names a rejected
/// checkpoint. The actors cannot play it, so the run waits on the learner's
/// next checkpoint until then.
pub const REJECTED_REPORT: Duration = Duration::from_secs(60);

/// Looks every `every`, starting one interval from now: the service reads
/// `latest.json` once before it starts listening.
pub async fn watch(sessions: Arc<Sessions>, every: Duration) {
    let mut ticks = interval(every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    ticks.tick().await;
    let mut reported: Option<Instant> = None;
    loop {
        ticks.tick().await;
        match sessions.refresh().await {
            Ok(Refresh::Swapped(checkpoint)) => {
                tracing::info!(%checkpoint, "serving a new latest checkpoint");
            }
            Ok(Refresh::NoCheckpoint | Refresh::Unchanged) => {}
            Err(error) => {
                tracing::error!(%error, "the new checkpoint was rejected; the previous one keeps serving");
                reported = Some(Instant::now());
            }
        }
        let Some(rejected) = sessions.rejected() else {
            continue;
        };
        if reported.is_none_or(|at| at.elapsed() >= REJECTED_REPORT) {
            tracing::error!(%rejected, "latest.json still names a checkpoint that failed its checks; the previous one keeps serving");
            reported = Some(Instant::now());
        }
    }
}
