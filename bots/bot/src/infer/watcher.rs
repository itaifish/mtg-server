//! Polls `latest.json` and swaps the latest checkpoint when it changes.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::{interval, MissedTickBehavior};

use crate::infer::sessions::{Refresh, Sessions};

/// Looks every `every`, starting one interval from now: the service reads
/// `latest.json` once before it starts listening.
pub async fn watch(sessions: Arc<Sessions>, every: Duration) {
    let mut ticks = interval(every);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    ticks.tick().await;
    loop {
        ticks.tick().await;
        match sessions.refresh().await {
            Ok(Refresh::Swapped(checkpoint)) => {
                tracing::info!(%checkpoint, "serving a new latest checkpoint");
            }
            Ok(Refresh::NoCheckpoint | Refresh::Unchanged) => {}
            Err(error) => {
                tracing::error!(%error, "the new checkpoint was rejected; the previous one keeps serving");
            }
        }
    }
}
