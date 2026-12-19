use std::time::Instant;

use mtg_engine::deck::format::Format;
use mtg_engine::game::match_state::MatchState;
use mtg_engine::replay::has_started;
use thiserror::Error;

use crate::player_tokens::PlayerTokens;
use crate::reconnect::Db;

pub(super) use self::rematch::is_rematch_lobby;
use self::rematch::{REMATCH_LOBBY_INDEX, REMATCH_SCHEMA};
use super::saved_by::THIS_BUILD;
use super::write::{Base, Landed, Reply, WriteId};
use super::{status_name, GameStore, StoredGame, WriteOutcome, INITIAL_VERSION};

mod rematch;

/// The schema of the match table and of the rematch table. A failure here
/// must stop the server, because no match could be saved.
pub(super) const MATCH_SCHEMA: [&str; 5] = [
    "CREATE TABLE IF NOT EXISTS matches (
        match_id TEXT PRIMARY KEY,
        format TEXT NOT NULL,
        state JSONB NOT NULL,
        player_tokens JSONB NOT NULL DEFAULT '{}',
        game_ids TEXT[] NOT NULL,
        version BIGINT NOT NULL DEFAULT 0,
        created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
        updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
    )",
    "CREATE INDEX IF NOT EXISTS idx_matches_game_ids ON matches USING GIN (game_ids)",
    "ALTER TABLE matches ADD COLUMN IF NOT EXISTS last_write_id UUID",
    REMATCH_SCHEMA,
    REMATCH_LOBBY_INDEX,
];

/// The last game of a match row, which is the game the match is playing or
/// played last. Every earlier game is finished, and a finished game is never
/// deleted, so the last game is the only one a purge can take.
const LAST_GAME_ID: &str = "game_ids[array_upper(game_ids, 1)]";

/// A statement that deletes the games matching `condition`, with every
/// match whose last game it deleted, and returns the number of games.
pub(super) fn delete_games_with_matches(condition: &str) -> String {
    format!(
        "WITH deleted_games AS (
             DELETE FROM games WHERE {condition} RETURNING game_id
         ), deleted_matches AS (
             DELETE FROM matches WHERE {LAST_GAME_ID} IN (SELECT game_id FROM deleted_games)
         )
         SELECT COUNT(*) FROM deleted_games"
    )
}

/// A statement that deletes the matches whose last game is gone.
pub(super) fn delete_orphan_matches() -> String {
    format!(
        "DELETE FROM matches m
         WHERE NOT EXISTS (SELECT 1 FROM games g WHERE g.game_id = m.{LAST_GAME_ID})"
    )
}

/// Inserts a game row with the same columns as `GameStore::create`, after
/// the match statement before it succeeds. `$1` to `$9` are the game,
/// `$15` is the write id and `$16` is this build.
const INSERT_GAME_AFTER_MATCH: &str = "INSERT INTO games
     (game_id, name, status, player_count, format, state, player_tokens, version,
      starting_state, last_write_id, saved_by, started_by)
     SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9, $15::text::uuid, $16::text,
            CASE WHEN $9::jsonb IS NOT NULL THEN $16::text END
     FROM written";

const SELECT_MATCH: &str =
    "SELECT state, player_tokens, version, format FROM matches WHERE match_id = $1";
const SELECT_MATCH_FOR_GAME: &str =
    "SELECT state, player_tokens, version, format FROM matches WHERE game_ids @> ARRAY[$1::text]";

/// A create found a different match already stored under its id.
#[derive(Debug, Error)]
#[error("match {match_id} already exists")]
pub struct DuplicateMatch {
    match_id: String,
}

/// A match and the tokens of its players, which every game of the match
/// shares.
#[derive(Clone)]
pub struct StoredMatch {
    pub state: MatchState,
    pub tokens: PlayerTokens,
    pub format: Format,
    /// Counts the saves of this match, like `StoredGame::version`.
    pub version: i64,
}

impl StoredMatch {
    pub fn new(state: MatchState, tokens: PlayerTokens, format: Format) -> Self {
        Self {
            state,
            tokens,
            format,
            version: INITIAL_VERSION,
        }
    }

    fn game_ids(&self) -> Vec<&str> {
        self.state
            .games
            .iter()
            .map(|game| game.game_id.as_str())
            .collect()
    }
}

/// The values of one game row in the order `INSERT_GAME_AFTER_MATCH` reads
/// them.
struct GameRow {
    game_id: String,
    name: String,
    status: &'static str,
    player_count: i32,
    format: &'static str,
    state: serde_json::Value,
    tokens: serde_json::Value,
    version: i64,
    starting_state: Option<serde_json::Value>,
}

impl GameRow {
    fn of(game: &StoredGame) -> Result<Self, anyhow::Error> {
        let state = serde_json::to_value(&game.state)?;
        Ok(Self {
            game_id: game.state.game_id.clone(),
            name: game.state.name.clone(),
            status: status_name(game.state.status),
            player_count: game.state.players.len() as i32,
            format: game.format.stored_name(),
            starting_state: has_started(game.state.status).then(|| state.clone()),
            state,
            tokens: serde_json::to_value(&game.tokens)?,
            version: game.version,
        })
    }
}

impl GameStore {
    /// Creates the match and its first game in one statement, so neither
    /// exists without the other. A send whose reply was lost is sent again,
    /// and a match the lost send inserted counts as this match.
    pub async fn create_match(
        &self,
        game: &StoredGame,
        stored: &StoredMatch,
    ) -> Result<(), anyhow::Error> {
        let row = GameRow::of(game)?;
        let match_json = serde_json::to_value(&stored.state)?;
        let match_tokens = serde_json::to_value(&stored.tokens)?;
        let game_ids = stored.game_ids();
        let write_id = WriteId::new();
        let sql = format!(
            "WITH written AS (
                 INSERT INTO matches
                 (match_id, format, state, player_tokens, game_ids, version, last_write_id)
                 VALUES ($10, $5, $11, $12, $13, $14, $15::text::uuid)
                 ON CONFLICT (match_id) DO NOTHING
                 RETURNING match_id
             ) {INSERT_GAME_AFTER_MATCH}"
        );
        let outcome = self
            .send_write(
                sql.as_str(),
                &[
                    &row.game_id,
                    &row.name,
                    &row.status,
                    &row.player_count,
                    &row.format,
                    &row.state,
                    &row.tokens,
                    &row.version,
                    &row.starting_state,
                    &stored.state.match_id,
                    &match_json,
                    &match_tokens,
                    &game_ids,
                    &stored.version,
                    &write_id.as_str(),
                    &THIS_BUILD,
                ],
                Reply::RowsAffected,
                Landed::MatchWrite {
                    match_id: &stored.state.match_id,
                    write_id: &write_id,
                    base: Base::Absent,
                },
            )
            .await?;
        if outcome == WriteOutcome::Conflict {
            return Err(DuplicateMatch {
                match_id: stored.state.match_id.clone(),
            }
            .into());
        }
        self.cache().put(game.clone(), Instant::now());
        Ok(())
    }

    pub async fn get_match(&self, match_id: &str) -> Result<Option<StoredMatch>, anyhow::Error> {
        read_match(&self.db, SELECT_MATCH, match_id).await
    }

    /// The match that `game_id` is a game of.
    pub async fn match_for_game(
        &self,
        game_id: &str,
    ) -> Result<Option<StoredMatch>, anyhow::Error> {
        read_match(&self.db, SELECT_MATCH_FOR_GAME, game_id).await
    }

    /// Saves the match if nobody saved it since it was read at
    /// `stored.version`.
    pub async fn save_match(&self, stored: &StoredMatch) -> Result<WriteOutcome, anyhow::Error> {
        let match_json = serde_json::to_value(&stored.state)?;
        let match_tokens = serde_json::to_value(&stored.tokens)?;
        let game_ids = stored.game_ids();
        let write_id = WriteId::new();
        self.send_write(
            "UPDATE matches
             SET state = $2, player_tokens = $3, game_ids = $4,
                 version = version + 1, updated_at = NOW(), last_write_id = $6::text::uuid
             WHERE match_id = $1 AND version = $5",
            &[
                &stored.state.match_id,
                &match_json,
                &match_tokens,
                &game_ids,
                &stored.version,
                &write_id.as_str(),
            ],
            Reply::RowsAffected,
            Landed::MatchWrite {
                match_id: &stored.state.match_id,
                write_id: &write_id,
                base: Base::Version(stored.version),
            },
        )
        .await
    }

    /// Saves the match like `save_match` and inserts its next game in the
    /// same statement. A conflict writes neither.
    pub async fn save_match_with_game(
        &self,
        stored: &StoredMatch,
        game: &StoredGame,
    ) -> Result<WriteOutcome, anyhow::Error> {
        let row = GameRow::of(game)?;
        let match_json = serde_json::to_value(&stored.state)?;
        let match_tokens = serde_json::to_value(&stored.tokens)?;
        let game_ids = stored.game_ids();
        let write_id = WriteId::new();
        let sql = format!(
            "WITH written AS (
                 UPDATE matches
                 SET state = $11, player_tokens = $12, game_ids = $13,
                     version = version + 1, updated_at = NOW(), last_write_id = $15::text::uuid
                 WHERE match_id = $10 AND version = $14
                 RETURNING match_id
             ), inserted AS ({INSERT_GAME_AFTER_MATCH} RETURNING game_id)
             SELECT COUNT(*) FROM inserted"
        );
        let outcome = self
            .send_write(
                sql.as_str(),
                &[
                    &row.game_id,
                    &row.name,
                    &row.status,
                    &row.player_count,
                    &row.format,
                    &row.state,
                    &row.tokens,
                    &row.version,
                    &row.starting_state,
                    &stored.state.match_id,
                    &match_json,
                    &match_tokens,
                    &game_ids,
                    &stored.version,
                    &write_id.as_str(),
                    &THIS_BUILD,
                ],
                Reply::CountColumn,
                Landed::MatchWrite {
                    match_id: &stored.state.match_id,
                    write_id: &write_id,
                    base: Base::Version(stored.version),
                },
            )
            .await?;
        if outcome == WriteOutcome::Written {
            self.cache().put(game.clone(), Instant::now());
        }
        Ok(outcome)
    }
}

async fn read_match(db: &Db, sql: &str, key: &str) -> Result<Option<StoredMatch>, anyhow::Error> {
    let Some(row) = db.query_opt(sql, &[&key]).await? else {
        return Ok(None);
    };
    let state_json: serde_json::Value = row.get(0);
    let tokens_json: serde_json::Value = row.get(1);
    let stored_format: String = row.get(3);
    let format = Format::from_stored_name(&stored_format)
        .ok_or_else(|| anyhow::anyhow!("unknown stored format {stored_format:?}"))?;
    Ok(Some(StoredMatch {
        state: serde_json::from_value(state_json)?,
        tokens: serde_json::from_value(tokens_json)?,
        format,
        version: row.get(2),
    }))
}
