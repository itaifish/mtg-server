//! Games held in memory, so that a run can be tested with no database.

use anyhow::anyhow;
use serde_json::json;

use super::args::Selection;
use super::check::GameRow;
use super::report::Report;
use super::source::{Games, Listing, Lookup};
use super::tests_check::{played_actions, row_after, CHANGED_TURN, TURN_FIELD};
use super::tests_run::Ran;
use super::{check_games, conclude};

pub(super) const BUILD: &str = "build-a";
pub(super) const OTHER_BUILD: &str = "build-b";
pub(super) const READ_ERROR: &str = "the connection dropped";
pub(super) const EVERY_GAME: Selection = Selection::All {
    since: None,
    limit: None,
};

/// A row whose log replays to its state.
pub(super) fn intact(saved_by: Option<&str>) -> GameRow {
    GameRow {
        saved_by: saved_by.map(str::to_string),
        ..row_after(&played_actions())
    }
}

/// A row whose stored state differs from the replay of its log.
pub(super) fn changed(saved_by: Option<&str>) -> GameRow {
    let mut row = intact(saved_by);
    row.state[TURN_FIELD] = json!(CHANGED_TURN);
    row
}

struct StoredGame {
    game_id: String,
    /// The build the listing finds in the row.
    listed_saver: Option<String>,
    row: Option<GameRow>,
}

/// Started games, newest first.
#[derive(Default)]
pub(super) struct MemoryGames {
    games: Vec<StoredGame>,
}

impl MemoryGames {
    pub(super) fn with(mut self, game_id: &str, row: GameRow) -> Self {
        self.games.push(StoredGame {
            game_id: game_id.to_string(),
            listed_saver: row.saved_by.clone(),
            row: Some(row),
        });
        self
    }

    /// A game that another build saves between the listing and the read.
    pub(super) fn with_saved_since_listed(mut self, game_id: &str, row: GameRow) -> Self {
        self.games.push(StoredGame {
            game_id: game_id.to_string(),
            listed_saver: Some(BUILD.to_string()),
            row: Some(row),
        });
        self
    }

    /// A game that `BUILD` saved and that fails to read.
    pub(super) fn with_unreadable(mut self, game_id: &str) -> Self {
        self.games.push(StoredGame {
            game_id: game_id.to_string(),
            listed_saver: Some(BUILD.to_string()),
            row: None,
        });
        self
    }
}

impl Games for MemoryGames {
    async fn started_games(
        &self,
        _since: Option<&str>,
        limit: Option<i64>,
        build: &str,
    ) -> Result<Listing, anyhow::Error> {
        let (saved_by_asker, others): (Vec<_>, Vec<_>) = self
            .games
            .iter()
            .partition(|game| game.listed_saver.as_deref() == Some(build));
        let limit = limit.map_or(usize::MAX, |limit| usize::try_from(limit).unwrap_or(0));
        Ok(Listing {
            game_ids: saved_by_asker
                .iter()
                .take(limit)
                .map(|game| game.game_id.clone())
                .collect(),
            saved_by_asker: i64::try_from(saved_by_asker.len())?,
            saved_by_another_build: i64::try_from(others.len())?,
        })
    }

    async fn game(&self, game_id: &str) -> Result<Lookup, anyhow::Error> {
        let Some(game) = self.games.iter().find(|game| game.game_id == game_id) else {
            return Ok(Lookup::Missing);
        };
        game.row
            .clone()
            .map(Lookup::Started)
            .ok_or_else(|| anyhow!("could not read game {game_id}: {READ_ERROR}"))
    }
}

/// Runs the check over `games` as `BUILD` and writes the result as the
/// command does.
pub(super) async fn ran_over(games: &MemoryGames, selection: &Selection) -> Ran {
    let mut report = Report::default();
    let outcome = check_games(games, selection, BUILD, &mut report).await;
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit_code = conclude(&report, outcome, &mut out, &mut err);
    Ran {
        exit_code,
        out: String::from_utf8(out).expect("the output is UTF-8"),
        err: String::from_utf8(err).expect("the errors are UTF-8"),
    }
}
