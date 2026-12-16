use std::env;
use std::time::Duration;

use anyhow::{anyhow, Context};
use tokio_postgres::Client;

use super::args::{Database, DATABASE_URL_FLAG};
use super::check::GameRow;
use crate::db::ConnectionConfig;

/// `ConnectionConfig::from_env` reads these and panics when neither is set.
pub const DATABASE_ENV_VARS: [&str; 2] = ["DB_SECRET", "DATABASE_URL"];

/// With `default_transaction_read_only` on, Postgres refuses every write on
/// the session. Postgres reads a `--since` date that names no time zone in
/// the time zone of the session.
const SESSION_SETTINGS: &str = "SELECT set_config('default_transaction_read_only', 'on', false),
            set_config('statement_timeout', $1, false),
            set_config('TimeZone', 'UTC', false)";

/// `$3` is the build that asks. A row with no `started_by` or no `saved_by`
/// was started or last saved by a build from before the column, so it
/// counts as a row of another build.
const STARTED_GAMES: &str = "WITH started AS (
         SELECT game_id, updated_at,
                COALESCE(started_by = $3 AND saved_by = $3, FALSE) AS comparable
         FROM games
         WHERE starting_state IS NOT NULL
           AND ($1::text IS NULL OR updated_at >= $1::text::timestamptz)
     )
     SELECT (SELECT COUNT(*) FROM started WHERE comparable),
            (SELECT COUNT(*) FROM started WHERE NOT comparable),
            ARRAY(SELECT game_id FROM started WHERE comparable
                  ORDER BY updated_at DESC, game_id
                  LIMIT $2)";

/// One statement reads the row and its log, so the two come from one
/// snapshot even while a server saves the game.
const GAME: &str = "SELECT g.starting_state, g.state, g.logged_actions, g.started_by, g.saved_by,
            COALESCE(
                (SELECT jsonb_agg(
                            jsonb_build_object('playerId', a.player_id, 'action', a.action)
                            ORDER BY a.sequence)
                 FROM game_actions a WHERE a.game_id = g.game_id),
                '[]'::jsonb)
     FROM games g WHERE g.game_id = $1";

/// The started games that match the filter of a run.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// The games the asking build started and saved last, newest first, up
    /// to the limit.
    pub game_ids: Vec<String>,
    /// How many games the asking build started and saved last, before the
    /// limit.
    pub comparable: i64,
    /// How many games another build started or saved last.
    pub of_another_build: i64,
}

/// Where a run reads the games from.
pub(super) trait Games {
    /// The started games last saved at or after `since`. Only the games
    /// that `build` started and saved last are listed by id.
    async fn started_games(
        &self,
        since: Option<&str>,
        limit: Option<i64>,
        build: &str,
    ) -> Result<Listing, anyhow::Error>;

    async fn game(&self, game_id: &str) -> Result<Lookup, anyhow::Error>;
}

pub enum Lookup {
    Missing,
    NotStarted,
    Started(GameRow),
}

pub fn environment_names_database(is_set: impl Fn(&str) -> bool) -> bool {
    DATABASE_ENV_VARS.iter().any(|name| is_set(name))
}

fn connection_config(database: &Database) -> Result<ConnectionConfig, anyhow::Error> {
    match database {
        Database::Url { url, tls } => Ok(ConnectionConfig::from_parts(url.clone(), *tls)),
        Database::Environment => {
            if !environment_names_database(|name| env::var_os(name).is_some()) {
                return Err(anyhow!(
                    "pass {DATABASE_URL_FLAG}, or set {}",
                    DATABASE_ENV_VARS.join(" or ")
                ));
            }
            ConnectionConfig::from_env()
        }
    }
}

/// A database session that can only read.
pub struct Source {
    client: Client,
}

impl Source {
    pub async fn connect(
        database: &Database,
        statement_timeout: Duration,
    ) -> Result<Self, anyhow::Error> {
        let client = connection_config(database)?
            .connect()
            .await
            .context("could not connect to the database")?;
        let timeout_millis = statement_timeout.as_millis().to_string();
        client
            .query_one(SESSION_SETTINGS, &[&timeout_millis])
            .await
            .context("could not set up the read-only session")?;
        Ok(Self { client })
    }

    #[cfg(test)]
    pub fn client(&self) -> &Client {
        &self.client
    }
}

impl Games for Source {
    async fn started_games(
        &self,
        since: Option<&str>,
        limit: Option<i64>,
        build: &str,
    ) -> Result<Listing, anyhow::Error> {
        let row = self
            .client
            .query_one(STARTED_GAMES, &[&since, &limit, &build])
            .await
            .context("could not list the started games")?;
        Ok(Listing {
            comparable: row.get(0),
            of_another_build: row.get(1),
            game_ids: row.get(2),
        })
    }

    async fn game(&self, game_id: &str) -> Result<Lookup, anyhow::Error> {
        let row = self
            .client
            .query_opt(GAME, &[&game_id])
            .await
            .with_context(|| format!("could not read game {game_id}"))?;
        let Some(row) = row else {
            return Ok(Lookup::Missing);
        };
        let starting_state: Option<serde_json::Value> = row.get(0);
        Ok(match starting_state {
            None => Lookup::NotStarted,
            Some(starting_state) => Lookup::Started(GameRow {
                starting_state,
                state: row.get(1),
                logged_actions: row.get(2),
                started_by: row.get(3),
                saved_by: row.get(4),
                actions: row.get(5),
            }),
        })
    }
}
