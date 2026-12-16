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

const STARTED_GAMES: &str = "SELECT game_id, COUNT(*) OVER ()
     FROM games
     WHERE starting_state IS NOT NULL
       AND ($1::text IS NULL OR updated_at >= $1::text::timestamptz)
     ORDER BY updated_at DESC, game_id
     LIMIT $2";

/// One statement reads the row and its log, so the two come from one
/// snapshot even while a server saves the game.
const GAME: &str = "SELECT g.starting_state, g.state, g.logged_actions,
            COALESCE(
                (SELECT jsonb_agg(
                            jsonb_build_object('playerId', a.player_id, 'action', a.action)
                            ORDER BY a.sequence)
                 FROM game_actions a WHERE a.game_id = g.game_id),
                '[]'::jsonb)
     FROM games g WHERE g.game_id = $1";

/// The started games a run checks, and how many started games matched the
/// filter before the limit.
#[derive(Debug, PartialEq, Eq)]
pub struct Listing {
    pub game_ids: Vec<String>,
    pub total: i64,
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

    /// The started games last saved at or after `since`, newest first.
    pub async fn started_games(
        &self,
        since: Option<&str>,
        limit: Option<i64>,
    ) -> Result<Listing, anyhow::Error> {
        let rows = self
            .client
            .query(STARTED_GAMES, &[&since, &limit])
            .await
            .context("could not list the started games")?;
        Ok(Listing {
            total: rows.first().map_or(0, |row| row.get(1)),
            game_ids: rows.iter().map(|row| row.get(0)).collect(),
        })
    }

    pub async fn game(&self, game_id: &str) -> Result<Lookup, anyhow::Error> {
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
                actions: row.get(3),
            }),
        })
    }

    #[cfg(test)]
    pub fn client(&self) -> &Client {
        &self.client
    }
}
