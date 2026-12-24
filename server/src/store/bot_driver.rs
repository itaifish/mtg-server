use std::time::Duration;

use super::GameStore;

/// Columns of the `games` table that say which bot task plays the game, and
/// until when. The statements below name them, so a failure to add them must
/// stop the server.
pub(super) const BOT_DRIVER_SCHEMA: [&str; 2] = [
    "ALTER TABLE games ADD COLUMN IF NOT EXISTS bot_driver TEXT",
    "ALTER TABLE games ADD COLUMN IF NOT EXISTS bot_driver_until TIMESTAMPTZ",
];

/// The database clock decides whether a lease is live, so the clocks of the
/// servers never have to agree.
const CLAIM_SQL: &str = "UPDATE games
     SET bot_driver = $2, bot_driver_until = NOW() + $3::float8 * INTERVAL '1 second'
     WHERE game_id = $1
       AND (bot_driver IS NULL OR bot_driver = $2 OR bot_driver_until < NOW())";

const RELEASE_SQL: &str = "UPDATE games
     SET bot_driver = NULL, bot_driver_until = NULL
     WHERE game_id = $1 AND bot_driver = $2";

impl GameStore {
    /// Makes `driver` the one task that plays the bot's seat in the game for
    /// the next `lease`, or renews its claim. Returns false while another
    /// task holds a lease that has not run out, or when the game is gone.
    pub async fn claim_bot_driver(
        &self,
        game_id: &str,
        driver: &str,
        lease: Duration,
    ) -> Result<bool, anyhow::Error> {
        let claimed = self
            .db
            .execute(CLAIM_SQL, &[&game_id, &driver, &lease.as_secs_f64()])
            .await?;
        Ok(claimed > 0)
    }

    /// Ends the claim of `driver`, so a task on any server can play the
    /// game's next decision at once. A claim that another task took over is
    /// left alone.
    pub async fn release_bot_driver(
        &self,
        game_id: &str,
        driver: &str,
    ) -> Result<(), anyhow::Error> {
        self.db.execute(RELEASE_SQL, &[&game_id, &driver]).await?;
        Ok(())
    }
}
