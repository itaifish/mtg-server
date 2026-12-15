use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::RwLock;
use tokio_postgres::Client;

use crate::game::state::{GameState, GameStatus};
use crate::player_tokens::PlayerTokens;

const ALL_STATUSES: [GameStatus; 5] = [
    GameStatus::WaitingForPlayers,
    GameStatus::ChoosingPlayOrder,
    GameStatus::ResolvingMulligans,
    GameStatus::InProgress,
    GameStatus::Finished,
];

/// Every game is stored as this format until the engine supports more.
const STORED_FORMAT: &str = "STANDARD";

/// The text in the `status` column. Existing rows hold these values, so a
/// change here needs a data migration.
fn status_name(status: GameStatus) -> &'static str {
    match status {
        GameStatus::WaitingForPlayers => "WaitingForPlayers",
        GameStatus::ChoosingPlayOrder => "ChoosingPlayOrder",
        GameStatus::ResolvingMulligans => "ResolvingMulligans",
        GameStatus::InProgress => "InProgress",
        GameStatus::Finished => "Finished",
    }
}

fn status_from_name(name: &str) -> Option<GameStatus> {
    ALL_STATUSES
        .into_iter()
        .find(|status| status_name(*status) == name)
}

/// A game and the secret tokens of its players. The tokens stay out of
/// `GameState` so that no view of the game state can leak them.
#[derive(Clone)]
pub struct StoredGame {
    pub state: GameState,
    pub tokens: PlayerTokens,
}

/// In-memory game store backed by Postgres.
/// Games live in memory for the sticky-session host. The DB is written on
/// every mutation so that games survive crashes and rebalances.
pub struct GameStore {
    games: RwLock<HashMap<String, StoredGame>>,
    db: Client,
}

impl GameStore {
    pub async fn new(db: Client) -> Result<Arc<Self>, anyhow::Error> {
        db.execute(
            "CREATE TABLE IF NOT EXISTS games (
                game_id TEXT PRIMARY KEY,
                name TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'WaitingForPlayers',
                player_count INTEGER NOT NULL DEFAULT 0,
                format TEXT NOT NULL DEFAULT 'STANDARD',
                state JSONB NOT NULL,
                player_tokens JSONB NOT NULL DEFAULT '{}',
                created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
                updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )",
            &[],
        )
        .await?;

        // A table created by an earlier version lacks these columns.
        for col in &[
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS name TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'WaitingForPlayers'",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS player_count INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS format TEXT NOT NULL DEFAULT 'STANDARD'",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()",
        ] {
            let _ = db.execute(*col, &[]).await;
        }

        // Without this column no player can prove who they are, so a failure
        // here must stop the server.
        db.execute(
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS player_tokens JSONB NOT NULL DEFAULT '{}'",
            &[],
        )
        .await?;

        let _ = db.execute(
            "CREATE INDEX IF NOT EXISTS idx_games_status_created ON games (status, created_at DESC)",
            &[],
        ).await;

        Ok(Arc::new(Self {
            games: RwLock::new(HashMap::new()),
            db,
        }))
    }

    pub async fn create(&self, game: StoredGame) -> Result<(), anyhow::Error> {
        let state = &game.state;
        let state_json = serde_json::to_value(state)?;
        let tokens_json = serde_json::to_value(&game.tokens)?;
        let player_count = state.players.len() as i32;
        self.db
            .execute(
                "INSERT INTO games (game_id, name, status, player_count, format, state, player_tokens)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
                &[
                    &state.game_id,
                    &state.name,
                    &status_name(state.status),
                    &player_count,
                    &STORED_FORMAT,
                    &state_json,
                    &tokens_json,
                ],
            )
            .await?;
        self.games
            .write()
            .await
            .insert(game.state.game_id.clone(), game);
        Ok(())
    }

    /// Reads from memory, or from the DB when the game is not cached.
    pub async fn get(&self, game_id: &str) -> Result<Option<StoredGame>, anyhow::Error> {
        if let Some(game) = self.games.read().await.get(game_id) {
            return Ok(Some(game.clone()));
        }

        let row = self
            .db
            .query_opt(
                "SELECT state, player_tokens FROM games WHERE game_id = $1",
                &[&game_id],
            )
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };

        let state_json: serde_json::Value = row.get(0);
        let tokens_json: serde_json::Value = row.get(1);
        let stored = serde_json::from_value::<GameState>(state_json).and_then(|state| {
            let tokens = serde_json::from_value::<PlayerTokens>(tokens_json)?;
            Ok(StoredGame { state, tokens })
        });

        match stored {
            Ok(game) => {
                self.games
                    .write()
                    .await
                    .insert(game_id.to_string(), game.clone());
                Ok(Some(game))
            }
            Err(e) => {
                tracing::warn!(game_id, %e, "stale game data, deleting");
                self.db
                    .execute("DELETE FROM games WHERE game_id = $1", &[&game_id])
                    .await?;
                Ok(None)
            }
        }
    }

    /// Saves a new game state. The player tokens stay as they are.
    pub async fn update(&self, state: GameState) -> Result<(), anyhow::Error> {
        let state_json = serde_json::to_value(&state)?;
        let player_count = state.players.len() as i32;
        self.db
            .execute(
                "UPDATE games SET state = $2, status = $3, player_count = $4, updated_at = NOW()
                 WHERE game_id = $1",
                &[
                    &state.game_id,
                    &state_json,
                    &status_name(state.status),
                    &player_count,
                ],
            )
            .await?;
        if let Some(game) = self.games.write().await.get_mut(&state.game_id) {
            game.state = state;
        }
        Ok(())
    }

    /// Saves a new game state and a new set of player tokens, for when a
    /// player joins or leaves.
    pub async fn update_with_tokens(&self, game: StoredGame) -> Result<(), anyhow::Error> {
        let state = &game.state;
        let state_json = serde_json::to_value(state)?;
        let tokens_json = serde_json::to_value(&game.tokens)?;
        let player_count = state.players.len() as i32;
        self.db
            .execute(
                "UPDATE games
                 SET state = $2, status = $3, player_count = $4, player_tokens = $5, updated_at = NOW()
                 WHERE game_id = $1",
                &[
                    &state.game_id,
                    &state_json,
                    &status_name(state.status),
                    &player_count,
                    &tokens_json,
                ],
            )
            .await?;
        self.games
            .write()
            .await
            .insert(game.state.game_id.clone(), game);
        Ok(())
    }

    pub async fn delete(&self, game_id: &str) -> Result<(), anyhow::Error> {
        self.db
            .execute("DELETE FROM games WHERE game_id = $1", &[&game_id])
            .await?;
        self.games.write().await.remove(game_id);
        Ok(())
    }

    /// Lists games, newest first. Without a status filter, finished games
    /// are left out. Reads the indexed columns and never the JSONB state.
    pub async fn list(
        &self,
        status: Option<GameStatus>,
        search: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<GameListItem>, anyhow::Error> {
        let status_filter = status.map(status_name);
        let finished = status_name(GameStatus::Finished);

        let rows = if let Some(name_search) = search {
            let pattern = format!("%{}%", name_search);
            if let Some(status_str) = &status_filter {
                self.db
                    .query(
                        "SELECT game_id, name, status, player_count, format, created_at
                         FROM games
                         WHERE status = $1 AND name ILIKE $2
                         ORDER BY created_at DESC
                         LIMIT $3 OFFSET $4",
                        &[status_str, &pattern, &limit, &offset],
                    )
                    .await?
            } else {
                self.db
                    .query(
                        "SELECT game_id, name, status, player_count, format, created_at
                         FROM games
                         WHERE status != $1 AND name ILIKE $2
                         ORDER BY created_at DESC
                         LIMIT $3 OFFSET $4",
                        &[&finished, &pattern, &limit, &offset],
                    )
                    .await?
            }
        } else if let Some(status_str) = &status_filter {
            self.db
                .query(
                    "SELECT game_id, name, status, player_count, format, created_at
                     FROM games
                     WHERE status = $1
                     ORDER BY created_at DESC
                     LIMIT $2 OFFSET $3",
                    &[status_str, &limit, &offset],
                )
                .await?
        } else {
            self.db
                .query(
                    "SELECT game_id, name, status, player_count, format, created_at
                     FROM games
                     WHERE status != $1
                     ORDER BY created_at DESC
                     LIMIT $2 OFFSET $3",
                    &[&finished, &limit, &offset],
                )
                .await?
        };

        Ok(rows
            .iter()
            .map(|row| {
                let status: String = row.get(2);
                GameListItem {
                    game_id: row.get(0),
                    name: row.get(1),
                    status: status_from_name(&status).unwrap_or(GameStatus::WaitingForPlayers),
                    player_count: row.get(3),
                }
            })
            .collect())
    }
}

/// What the lobby list shows for one game. Built without reading the JSONB
/// state.
pub struct GameListItem {
    pub game_id: String,
    pub name: String,
    pub status: GameStatus,
    pub player_count: i32,
}

#[cfg(test)]
mod tests;
