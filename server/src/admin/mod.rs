//! The commands of the `mtg-admin` binary.

use std::io::Write;

use anyhow::anyhow;

use self::args::{
    Command, ReplayCheckArgs, Selection, ALL_FLAG, DATABASE_URL_FLAG, DEFAULT_STATEMENT_TIMEOUT,
    GAME_ID_FLAG, LIMIT_FLAG, REPLAY_CHECK, SINCE_FLAG, STATEMENT_TIMEOUT_FLAG, TLS_FLAG,
};
use self::check::{check, guarded, GameRow};
use self::report::Report;
use self::source::{Games, Lookup, Source, DATABASE_ENV_VARS};
use crate::store::saved_by::THIS_BUILD;

pub mod args;
pub mod check;
pub mod diff;
pub mod report;
pub mod source;

pub const EXIT_MATCH: u8 = 0;
pub const EXIT_MISMATCH: u8 = 1;
/// The arguments were wrong, or the database could not be read.
pub const EXIT_ERROR: u8 = 2;
const OPTION_WIDTH: usize = 28;
const REQUIRE_TLS: &str = "sslmode=require";
const SINCE_EXAMPLE: &str = "2026-12-15 or 2026-12-15T18:00:00Z";
pub(super) const NOTHING_COMPARED: &str =
    "another build started or last saved every started game, so the run compared none";

/// Each option as it is typed and what it does.
fn options() -> [(String, String); 7] {
    [
        (format!("{GAME_ID_FLAG} ID"), "check one game".to_string()),
        (
            ALL_FLAG.to_string(),
            "check every started game, newest first".to_string(),
        ),
        (
            format!("{SINCE_FLAG} DATE"),
            format!(
                "with {ALL_FLAG}: only games saved at or after DATE in UTC, such as {SINCE_EXAMPLE}"
            ),
        ),
        (
            format!("{LIMIT_FLAG} N"),
            format!("with {ALL_FLAG}: check at most N games"),
        ),
        (
            format!("{DATABASE_URL_FLAG} URL"),
            format!(
                "a Postgres connection string; without it, {} as for the server",
                DATABASE_ENV_VARS.join(" or ")
            ),
        ),
        (
            TLS_FLAG.to_string(),
            format!("use TLS with {DATABASE_URL_FLAG}; {REQUIRE_TLS} in the URL refuses a plain connection"),
        ),
        (
            format!("{STATEMENT_TIMEOUT_FLAG} N"),
            format!(
                "cancel a statement after N seconds (default {})",
                DEFAULT_STATEMENT_TIMEOUT.as_secs()
            ),
        ),
    ]
}

pub fn usage() -> String {
    let mut text = format!(
        "Usage: mtg-admin {REPLAY_CHECK} ({GAME_ID_FLAG} ID | {ALL_FLAG}) [options]

Replays the action log of each started game from its starting state and
compares the result with the stored state. It only reads the database.

It compares only the games that this build started and saved last, and
counts the rest as skipped: another engine played part of such a log, and
a row that an earlier build saved lacks the state fields added since. This
build is {THIS_BUILD}.

Exit code: {EXIT_MATCH} when every compared game matches, {EXIT_MISMATCH} when a game does not, {EXIT_ERROR} on any other error.
With {ALL_FLAG} and no {SINCE_FLAG}, a database with no started game is an error,
and so is a run that skipped every started game.

"
    );
    for (option, meaning) in options() {
        text.push_str(&format!("  {option:<OPTION_WIDTH$}{meaning}\n"));
    }
    text
}

fn examine(report: &mut Report, game_id: &str, row: &GameRow, build: &str) {
    if row.was_played_by(build) {
        report.record(game_id, guarded(|| check(row)));
    } else {
        report.skip(1);
    }
}

/// Checks the selected games that `build` started and saved last, and adds
/// what it finds to `report`. After an error the report still holds the games checked
/// before it.
async fn check_games(
    games: &impl Games,
    selection: &Selection,
    build: &str,
    report: &mut Report,
) -> Result<(), anyhow::Error> {
    match selection {
        Selection::Game(game_id) => match games.game(game_id).await? {
            Lookup::Missing => Err(anyhow!("game {game_id} does not exist")),
            Lookup::NotStarted => Err(anyhow!("game {game_id} has not started, so it has no log")),
            Lookup::Started(row) => {
                examine(report, game_id, &row, build);
                Ok(())
            }
        },
        Selection::All { since, limit } => {
            let listing = games.started_games(since.as_deref(), *limit, build).await?;
            let started = listing.comparable + listing.of_another_build;
            if started == 0 && since.is_none() {
                return Err(anyhow!(
                    "the database holds no started game, as a copy that lost its games would \
                     (pass {SINCE_FLAG} if none is expected)"
                ));
            }
            report.skip(listing.of_another_build);
            let listed = i64::try_from(listing.game_ids.len()).unwrap_or(i64::MAX);
            report.leave_unchecked(listing.comparable.saturating_sub(listed));
            for (index, game_id) in listing.game_ids.iter().enumerate() {
                match games.game(game_id).await {
                    Ok(Lookup::Started(row)) => examine(report, game_id, &row, build),
                    // A game deleted since the listing has nothing to check.
                    Ok(Lookup::Missing | Lookup::NotStarted) => {}
                    Err(error) => {
                        report.stop_before(listing.game_ids.len() - index);
                        return Err(error);
                    }
                }
            }
            if since.is_none() && report.only_skipped() {
                return Err(anyhow!(
                    "{NOTHING_COMPARED} (pass {SINCE_FLAG} if that is expected)"
                ));
            }
            Ok(())
        }
    }
}

async fn replay_check(args: &ReplayCheckArgs, report: &mut Report) -> Result<(), anyhow::Error> {
    let source = Source::connect(&args.database, args.statement_timeout).await?;
    check_games(&source, &args.selection, THIS_BUILD, report).await
}

/// Writes what the run found, then the error that ended it, and returns
/// the exit code of the process. A run that ended in an error before it
/// looked at a game writes only the error.
fn conclude(
    report: &Report,
    outcome: Result<(), anyhow::Error>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    let mut exit_code = if report.passed() {
        EXIT_MATCH
    } else {
        EXIT_MISMATCH
    };
    if outcome.is_ok() || !report.is_empty() {
        if let Err(error) = report.write(out) {
            let _ = writeln!(err, "error: could not write the report: {error}");
            exit_code = EXIT_ERROR;
        }
    }
    if let Err(error) = outcome {
        let _ = writeln!(err, "error: {error:#}");
        exit_code = EXIT_ERROR;
    }
    exit_code
}

/// Runs the command in `args`, which excludes the program name, and returns
/// the exit code of the process.
pub async fn run(args: &[String], out: &mut impl Write, err: &mut impl Write) -> u8 {
    let command = match args::parse(args) {
        Ok(command) => command,
        Err(error) => {
            let _ = write!(err, "error: {error}\n\n{}", usage());
            return EXIT_ERROR;
        }
    };
    let args = match command {
        Command::Help => {
            let _ = write!(out, "{}", usage());
            return EXIT_MATCH;
        }
        Command::ReplayCheck(args) => args,
    };
    let mut report = Report::default();
    let outcome = replay_check(&args, &mut report).await;
    conclude(&report, outcome, out, err)
}

#[cfg(test)]
mod test_games;
#[cfg(test)]
mod tests_args;
#[cfg(test)]
mod tests_check;
#[cfg(test)]
mod tests_check_first_id;
#[cfg(test)]
mod tests_diff;
#[cfg(test)]
mod tests_postgres;
#[cfg(test)]
mod tests_postgres_saved_by;
#[cfg(test)]
mod tests_postgres_started_by;
#[cfg(test)]
mod tests_report;
#[cfg(test)]
mod tests_run;
#[cfg(test)]
mod tests_saved_by;
#[cfg(test)]
mod tests_started_by;
#[cfg(test)]
mod tests_stopped_run;
