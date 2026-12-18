use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use thiserror::Error;

use crate::deck::format::Format;
use crate::game::state::{GameState, GameStatus};
use crate::player_tokens::PlayerTokens;
use crate::reconnect::Db;

use self::action::LoggedAction;
use self::cache::GameCache;
use self::locks::{GameGuard, GameLocks};
use self::matches::{
    delete_games_with_matches, delete_orphan_matches, is_rematch_lobby, MATCH_SCHEMA,
};
use self::replay::{has_started, GameLog};
use self::saved_by::THIS_BUILD;
use self::search::contains_pattern;
use self::write::{Base, Landed, Reply, WriteId};

pub mod action;
mod cache;
mod cards;
mod locks;
pub mod matches;
pub mod replay;
pub mod saved_by;
mod search;
mod write;

pub use self::write::Unconfirmed;

const ALL_STATUSES: [GameStatus; 5] = [
    GameStatus::WaitingForPlayers,
    GameStatus::ChoosingPlayOrder,
    GameStatus::ResolvingMulligans,
    GameStatus::InProgress,
    GameStatus::Finished,
];

/// A game nobody has touched for this long is read again from the DB.
const CACHE_TTL: Duration = Duration::from_secs(30 * 60);
const CACHE_CAPACITY: usize = 1000;
const INITIAL_VERSION: i64 = 0;

const LISTED_STATUS_IS: &str = "status = $1";
const LISTED_STATUS_IS_NOT: &str = "status != $1";

/// The statement behind `GameStore::list`. `$1` is the status that
/// `status_condition` compares, `$2` the name pattern or NULL for every
/// name, `$3` the status of a lobby, and `$4` and `$5` the page.
fn list_statement(status_condition: &str) -> String {
    format!(
        "SELECT game_id, name, status, player_count, format, created_at
         FROM games
         WHERE {status_condition}
           AND ($2::text IS NULL OR name ILIKE $2 ESCAPE '\\')
           AND NOT {rematch_lobby}
         ORDER BY created_at DESC
         LIMIT $4 OFFSET $5",
        rematch_lobby = is_rematch_lobby("$3"),
    )
}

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
    pub format: Format,
    /// Counts the saves of this game. A save succeeds only against the
    /// version it read, so two writers can never both win.
    pub version: i64,
}

impl StoredGame {
    pub fn new(state: GameState, tokens: PlayerTokens, format: Format) -> Self {
        Self {
            state,
            tokens,
            format,
            version: INITIAL_VERSION,
        }
    }
}

/// Whether a conditional write found the version it expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    Written,
    Conflict,
}

/// Game store backed by Postgres, with recently used games cached in memory.
/// Every mutation writes the DB, so that games survive crashes and several
/// servers can share them.
pub struct GameStore {
    cache: Mutex<GameCache>,
    locks: GameLocks,
    db: Db,
}

impl GameStore {
    pub async fn new(db: Db) -> Result<Arc<Self>, anyhow::Error> {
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

        // A table created by an earlier version lacks these columns. Every
        // save names them, so a failure here must stop the server.
        for col in &[
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS name TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'WaitingForPlayers'",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS player_count INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()",
        ] {
            db.execute(col, &[]).await?;
        }

        // Without these columns no player can prove who they are, the format
        // cannot be checked, concurrent saves overwrite each other, and a
        // write whose reply was lost cannot tell whether it landed, so a
        // failure here must stop the server.
        //
        // A row saved before the format column existed reads as STANDARD,
        // which has no deck rules, so a player joining such a lobby is not
        // checked against the format it was meant to be. Nothing recorded
        // the intended format, so no backfill is possible. Lobbies expire
        // after LOBBY_IDLE_LIMIT, which bounds how long such a row can take
        // a join.
        for col in &[
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS format TEXT NOT NULL DEFAULT 'STANDARD'",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS player_tokens JSONB NOT NULL DEFAULT '{}'",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS version BIGINT NOT NULL DEFAULT 0",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS last_write_id UUID",
        ] {
            db.execute(col, &[]).await?;
        }

        // A save that cannot record its action would let the log and the
        // state drift apart, so a failure here must stop the server too.
        for statement in &[
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS starting_state JSONB",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS logged_actions BIGINT NOT NULL DEFAULT 0",
            "CREATE TABLE IF NOT EXISTS game_actions (
                game_id TEXT NOT NULL REFERENCES games (game_id) ON DELETE CASCADE,
                sequence BIGINT NOT NULL,
                player_id TEXT NOT NULL,
                action JSONB NOT NULL,
                created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
                PRIMARY KEY (game_id, sequence)
            )",
        ] {
            db.execute(statement, &[]).await?;
        }

        // Every save names these columns, so a failure here must stop the
        // server. `saved_by` is NULL in a row until a build that has the
        // column saves it. `started_by` is NULL in a game that has not
        // started, and stays NULL in a game that started before the column
        // existed.
        for statement in &[
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS saved_by TEXT",
            "ALTER TABLE games ADD COLUMN IF NOT EXISTS started_by TEXT",
        ] {
            db.execute(statement, &[]).await?;
        }

        for statement in &MATCH_SCHEMA {
            db.execute(statement, &[]).await?;
        }
        let orphans = db.execute(&delete_orphan_matches(), &[]).await?;
        if orphans > 0 {
            tracing::info!(orphans, "deleted matches whose last game is gone");
        }

        db.execute(
            "CREATE INDEX IF NOT EXISTS idx_games_status_created ON games (status, created_at DESC)",
            &[],
        )
        .await?;

        Ok(Arc::new(Self {
            cache: Mutex::new(GameCache::new(CACHE_TTL, CACHE_CAPACITY)),
            locks: GameLocks::default(),
            db,
        }))
    }

    /// Waits until no other request on this server is changing the game.
    pub async fn lock(&self, game_id: &str) -> GameGuard {
        self.locks.lock(game_id).await
    }

    fn cache(&self) -> MutexGuard<'_, GameCache> {
        self.cache.lock().expect("game cache poisoned")
    }

    /// Drops the cached copy, so that the next read comes from the DB.
    pub fn forget(&self, game_id: &str) {
        self.cache().remove(game_id);
    }

    /// Inserts the game. A send whose reply was lost is sent again, and a
    /// row the lost send inserted counts as this game.
    pub async fn create(&self, game: StoredGame) -> Result<(), anyhow::Error> {
        let state = &game.state;
        let state_json = serde_json::to_value(state)?;
        let tokens_json = serde_json::to_value(&game.tokens)?;
        let player_count = state.players.len() as i32;
        let starting_state = has_started(state.status).then(|| state_json.clone());
        let write_id = WriteId::new();
        let outcome = self
            .send_write(
                "INSERT INTO games
                 (game_id, name, status, player_count, format, state, player_tokens, version,
                  starting_state, last_write_id, saved_by, started_by)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::text::uuid, $11,
                         CASE WHEN $9::jsonb IS NOT NULL THEN $11 END)
                 ON CONFLICT (game_id) DO NOTHING",
                &[
                    &state.game_id,
                    &state.name,
                    &status_name(state.status),
                    &player_count,
                    &game.format.stored_name(),
                    &state_json,
                    &tokens_json,
                    &game.version,
                    &starting_state,
                    &write_id.as_str(),
                    &THIS_BUILD,
                ],
                Reply::RowsAffected,
                Landed::GameWrite {
                    game_id: &state.game_id,
                    write_id: &write_id,
                    base: Base::Absent,
                },
            )
            .await?;
        if outcome == WriteOutcome::Conflict {
            return Err(DuplicateGame {
                game_id: state.game_id.clone(),
            }
            .into());
        }
        self.cache().put(game, Instant::now());
        Ok(())
    }

    /// Reads the game. A cached copy is used only while its version matches
    /// the row, because another server may have saved the game since.
    pub async fn get(&self, game_id: &str) -> Result<Option<StoredGame>, anyhow::Error> {
        let cached = self.cache().get(game_id, Instant::now());
        if let Some(game) = cached {
            match self.stored_version(game_id).await? {
                Some(version) if version == game.version => return Ok(Some(game)),
                Some(_) => {}
                None => {
                    self.forget(game_id);
                    return Ok(None);
                }
            }
        }
        self.load(game_id).await
    }

    async fn stored_version(&self, game_id: &str) -> Result<Option<i64>, anyhow::Error> {
        let row = self
            .db
            .query_opt("SELECT version FROM games WHERE game_id = $1", &[&game_id])
            .await?;
        Ok(row.map(|row| row.get(0)))
    }

    /// Reads the game from the DB and caches it. A row this server cannot
    /// read is left in place, so that a fixed server can still load it.
    async fn load(&self, game_id: &str) -> Result<Option<StoredGame>, anyhow::Error> {
        let row = self
            .db
            .query_opt(
                "SELECT state, player_tokens, version, format FROM games WHERE game_id = $1",
                &[&game_id],
            )
            .await?;
        let Some(row) = row else {
            self.forget(game_id);
            return Ok(None);
        };

        let state_json: serde_json::Value = row.get(0);
        let tokens_json: serde_json::Value = row.get(1);
        let version: i64 = row.get(2);
        let stored_format: String = row.get(3);
        let stored: Result<StoredGame, anyhow::Error> = (|| {
            let format = Format::from_stored_name(&stored_format)
                .ok_or_else(|| anyhow::anyhow!("unknown stored format {stored_format:?}"))?;
            let state = serde_json::from_value::<GameState>(state_json)?;
            let tokens = serde_json::from_value::<PlayerTokens>(tokens_json)?;
            Ok(StoredGame {
                state,
                tokens,
                format,
                version,
            })
        })();

        match stored {
            Ok(game) => {
                self.cache().put(game.clone(), Instant::now());
                Ok(Some(game))
            }
            Err(e) => {
                tracing::error!(game_id, version, %e, "stored game could not be read");
                self.forget(game_id);
                Err(UnreadableGame {
                    game_id: game_id.to_string(),
                    source: e,
                }
                .into())
            }
        }
    }

    /// Saves the state and tokens of `game` if nobody saved it since it was
    /// read at `game.version`.
    pub async fn save(&self, game: &StoredGame) -> Result<WriteOutcome, anyhow::Error> {
        self.write(game, None).await
    }

    /// Saves `game` like `save` and, once the game has started, appends
    /// `action` to its log in the same statement. A conflict writes neither.
    pub async fn save_action(
        &self,
        game: &StoredGame,
        action: &LoggedAction,
    ) -> Result<WriteOutcome, anyhow::Error> {
        self.write(game, Some(action)).await
    }

    /// The first save of a started game stores its state as the start of the
    /// log, and this build as the one that started it. The shared client
    /// cannot open a transaction while other requests use it, so the update
    /// and the append are one statement. The version check makes a second
    /// send of the statement change nothing, and the write id tells whether
    /// a send whose reply was lost landed.
    async fn write(
        &self,
        game: &StoredGame,
        action: Option<&LoggedAction>,
    ) -> Result<WriteOutcome, anyhow::Error> {
        let state = &game.state;
        let state_json = serde_json::to_value(state)?;
        let tokens_json = serde_json::to_value(&game.tokens)?;
        let player_count = state.players.len() as i32;
        let starting_state = has_started(state.status).then(|| state_json.clone());
        let action_json = action
            .map(|logged| serde_json::to_value(&logged.action))
            .transpose()?;
        let player_id = action.map(|logged| logged.player_id.as_str());
        let write_id = WriteId::new();
        let outcome = self
            .send_write(
                "WITH started AS (
                     SELECT starting_state IS NOT NULL AS logs
                     FROM games WHERE game_id = $1 AND version = $6
                 ), saved AS (
                     UPDATE games
                     SET state = $2, status = $3, player_count = $4, player_tokens = $5,
                         version = version + 1, updated_at = NOW(),
                         last_write_id = $10::text::uuid, saved_by = $11,
                         starting_state = COALESCE(starting_state, $7),
                         started_by = CASE WHEN starting_state IS NULL
                                                AND $7::jsonb IS NOT NULL
                                           THEN $11 ELSE started_by END,
                         logged_actions = logged_actions
                             + CASE WHEN starting_state IS NOT NULL AND $8::jsonb IS NOT NULL
                                    THEN 1 ELSE 0 END
                     WHERE game_id = $1 AND version = $6
                     RETURNING game_id, logged_actions
                 ), appended AS (
                     INSERT INTO game_actions (game_id, sequence, player_id, action)
                     SELECT saved.game_id, saved.logged_actions - 1, $9, $8
                     FROM saved, started
                     WHERE started.logs AND $8::jsonb IS NOT NULL
                 )
                 SELECT COUNT(*) FROM saved",
                &[
                    &state.game_id,
                    &state_json,
                    &status_name(state.status),
                    &player_count,
                    &tokens_json,
                    &game.version,
                    &starting_state,
                    &action_json,
                    &player_id,
                    &write_id.as_str(),
                    &THIS_BUILD,
                ],
                Reply::CountColumn,
                Landed::GameWrite {
                    game_id: &state.game_id,
                    write_id: &write_id,
                    base: Base::Version(game.version),
                },
            )
            .await?;
        match outcome {
            WriteOutcome::Written => {
                let saved = StoredGame {
                    version: game.version + 1,
                    ..game.clone()
                };
                self.cache().put(saved, Instant::now());
            }
            WriteOutcome::Conflict => self.forget(&state.game_id),
        }
        Ok(outcome)
    }

    /// The starting state and every logged action of the game, read in one
    /// statement so that the two agree. `None` when the game does not exist
    /// or has not started.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "nothing in the server reads the log yet")
    )]
    pub async fn game_log(&self, game_id: &str) -> Result<Option<GameLog>, anyhow::Error> {
        let row = self
            .db
            .query_opt(
                "SELECT g.starting_state,
                        COALESCE(
                            (SELECT jsonb_agg(
                                        jsonb_build_object('playerId', a.player_id,
                                                           'action', a.action)
                                        ORDER BY a.sequence)
                             FROM game_actions a WHERE a.game_id = g.game_id),
                            '[]'::jsonb)
                 FROM games g WHERE g.game_id = $1",
                &[&game_id],
            )
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let starting_state: Option<serde_json::Value> = row.get(0);
        let Some(starting_state) = starting_state else {
            return Ok(None);
        };
        let actions: serde_json::Value = row.get(1);
        Ok(Some(GameLog {
            starting_state: serde_json::from_value(starting_state)?,
            actions: serde_json::from_value(actions)?,
        }))
    }

    /// Deletes the game if nobody saved it since it was read at `version`,
    /// and the match it is the last game of. After a lost reply, a row that
    /// is gone counts as deleted by this call.
    pub async fn delete(&self, game_id: &str, version: i64) -> Result<WriteOutcome, anyhow::Error> {
        let outcome = self
            .send_write(
                &delete_games_with_matches("game_id = $1 AND version = $2"),
                &[&game_id, &version],
                Reply::CountColumn,
                Landed::GameDeleted { game_id },
            )
            .await?;
        self.forget(game_id);
        Ok(outcome)
    }

    /// Deletes every game that has not started and that nobody has changed
    /// for `idle_limit`, with the matches they are the last game of. The
    /// age is measured on the DB clock, which also set `updated_at`. Returns
    /// how many games it deleted.
    pub async fn purge_idle_lobbies(&self, idle_limit: Duration) -> Result<u64, anyhow::Error> {
        let not_started: Vec<&str> = ALL_STATUSES
            .into_iter()
            .filter(|status| !has_started(*status))
            .map(status_name)
            .collect();
        let row = self
            .db
            .query_one(
                &delete_games_with_matches(
                    "status = ANY($1) AND updated_at < NOW() - make_interval(secs => $2)",
                ),
                &[&not_started, &idle_limit.as_secs_f64()],
            )
            .await?;
        Ok(row.get::<_, i64>(0).unsigned_abs())
    }

    /// Lists games, newest first. Without a status filter, finished games
    /// are left out. A lobby recorded as the rematch lobby of a finished
    /// game is left out too, so that only the players of that game, who are
    /// told its id, take its seats. Reads the indexed columns and never the
    /// JSONB state.
    pub async fn list(
        &self,
        status: Option<GameStatus>,
        search: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<GameListItem>, anyhow::Error> {
        let (status_condition, status) = match status {
            Some(status) => (LISTED_STATUS_IS, status),
            None => (LISTED_STATUS_IS_NOT, GameStatus::Finished),
        };
        let pattern = search.map(contains_pattern);
        let rows = self
            .db
            .query(
                &list_statement(status_condition),
                &[
                    &status_name(status),
                    &pattern,
                    &status_name(GameStatus::WaitingForPlayers),
                    &limit,
                    &offset,
                ],
            )
            .await?;

        Ok(rows
            .iter()
            .map(|row| {
                let game_id: String = row.get(0);
                let format_name: String = row.get(4);
                let format =
                    Format::from_stored_name(&format_name).ok_or_else(|| UnknownStoredFormat {
                        game_id: game_id.clone(),
                        format: format_name.clone(),
                    })?;
                Ok(GameListItem {
                    game_id,
                    name: row.get(1),
                    status: status_from_name(&row.get::<_, String>(2))
                        .unwrap_or(GameStatus::WaitingForPlayers),
                    player_count: row.get(3),
                    format,
                })
            })
            .collect::<Result<Vec<_>, UnknownStoredFormat>>()?)
    }

    pub async fn health_check(&self) -> Result<(), anyhow::Error> {
        self.db.health_check().await
    }
}

/// A stored game whose state or tokens no longer deserialize.
#[derive(Debug, Error)]
#[error("game {game_id} could not be read")]
pub struct UnreadableGame {
    game_id: String,
    #[source]
    source: anyhow::Error,
}

/// A create found a different game already stored under its id.
#[derive(Debug, Error)]
#[error("game {game_id} already exists")]
pub struct DuplicateGame {
    game_id: String,
}

/// What the lobby list shows for one game. Built without reading the JSONB
/// state.
pub struct GameListItem {
    pub game_id: String,
    pub name: String,
    pub status: GameStatus,
    pub player_count: i32,
    pub format: Format,
}

/// A row whose format name is not one this server can validate.
#[derive(Debug, Error)]
#[error("game {game_id} has unknown stored format {format:?}")]
pub struct UnknownStoredFormat {
    game_id: String,
    format: String,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_action_priority;
#[cfg(test)]
mod tests_action_version;
#[cfg(test)]
mod tests_cache;
#[cfg(test)]
mod tests_format;
#[cfg(test)]
mod tests_locks;
#[cfg(test)]
mod tests_lost_reply;
#[cfg(test)]
mod tests_postgres;
#[cfg(test)]
mod tests_postgres_log;
#[cfg(test)]
mod tests_postgres_match_seats;
#[cfg(test)]
mod tests_postgres_matches;
#[cfg(test)]
mod tests_postgres_migration;
#[cfg(test)]
mod tests_postgres_reconnect;
#[cfg(test)]
mod tests_postgres_saved_by;
#[cfg(test)]
mod tests_postgres_started_by;
#[cfg(test)]
mod tests_postgres_unconfirmed;
#[cfg(test)]
mod tests_purge;
#[cfg(test)]
mod tests_read_back;
#[cfg(test)]
mod tests_replay;
#[cfg(test)]
mod tests_replay_soak;
#[cfg(test)]
mod tests_search;
#[cfg(test)]
mod tests_state_size;
#[cfg(test)]
mod tests_stored_shape;
#[cfg(test)]
mod tests_write;
