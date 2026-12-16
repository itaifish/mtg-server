use crate::game::state::GameStatus;
use crate::store::{status_name, GameStore};

/// One row for each finished game whose players asked for a rematch, with
/// the lobby they play it in. The row is deleted with the finished game.
pub(in crate::store) const REMATCH_SCHEMA: &str = "CREATE TABLE IF NOT EXISTS rematches (
    finished_game_id TEXT PRIMARY KEY REFERENCES games (game_id) ON DELETE CASCADE,
    rematch_game_id TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
)";

/// Records the lobby `$2` for the finished game `$1` and returns it, unless
/// the row already names a game in the status `$3`. Then it changes nothing
/// and returns no row.
const OFFER_REMATCH: &str = "INSERT INTO rematches (finished_game_id, rematch_game_id)
     VALUES ($1, $2)
     ON CONFLICT (finished_game_id) DO UPDATE
     SET rematch_game_id = EXCLUDED.rematch_game_id, updated_at = NOW()
     WHERE NOT EXISTS (
         SELECT 1 FROM games g
         WHERE g.game_id = rematches.rematch_game_id AND g.status = $3
     )
     RETURNING rematch_game_id";

const SELECT_OPEN_REMATCH: &str = "SELECT r.rematch_game_id FROM rematches r
     JOIN games g ON g.game_id = r.rematch_game_id
     WHERE r.finished_game_id = $1 AND g.status = $2";

impl GameStore {
    /// Records `lobby_id` as the rematch lobby of `finished_game_id`, unless
    /// the lobby recorded for it still waits for players. Returns the lobby
    /// recorded after the call.
    ///
    /// `None` means the recorded lobby stopped waiting between the two
    /// statements, so the caller offers again.
    pub async fn offer_rematch(
        &self,
        finished_game_id: &str,
        lobby_id: &str,
    ) -> Result<Option<String>, anyhow::Error> {
        let waiting = status_name(GameStatus::WaitingForPlayers);
        let recorded = self
            .db
            .query_opt(OFFER_REMATCH, &[&finished_game_id, &lobby_id, &waiting])
            .await?;
        match recorded {
            Some(row) => Ok(Some(row.get(0))),
            None => self.open_rematch(finished_game_id).await,
        }
    }

    /// The rematch lobby recorded for `finished_game_id`, while that lobby
    /// still waits for players.
    pub async fn open_rematch(
        &self,
        finished_game_id: &str,
    ) -> Result<Option<String>, anyhow::Error> {
        let waiting = status_name(GameStatus::WaitingForPlayers);
        let row = self
            .db
            .query_opt(SELECT_OPEN_REMATCH, &[&finished_game_id, &waiting])
            .await?;
        Ok(row.map(|row| row.get(0)))
    }
}

#[cfg(test)]
mod tests_postgres;
