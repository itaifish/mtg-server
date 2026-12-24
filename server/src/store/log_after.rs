use mtg_engine::action::LoggedAction;

use super::GameStore;

/// The logged actions of a game from a sequence number on, in order.
const ACTIONS_FROM_SQL: &str = "SELECT COALESCE(
         jsonb_agg(jsonb_build_object('playerId', player_id, 'action', action)
                   ORDER BY sequence),
         '[]'::jsonb)
     FROM game_actions WHERE game_id = $1 AND sequence >= $2";

impl GameStore {
    /// The logged actions of the game after the first `followed` of them, so
    /// a reader that has applied those reads only the rest. Empty when the
    /// game is gone or has not started.
    pub async fn logged_actions_after(
        &self,
        game_id: &str,
        followed: usize,
    ) -> Result<Vec<LoggedAction>, anyhow::Error> {
        let from = i64::try_from(followed)?;
        let row = self
            .db
            .query_one(ACTIONS_FROM_SQL, &[&game_id, &from])
            .await?;
        let actions: serde_json::Value = row.get(0);
        Ok(serde_json::from_value(actions)?)
    }
}
