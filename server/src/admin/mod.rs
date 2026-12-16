//! The commands of the `mtg-admin` binary.

use std::io::Write;

use anyhow::anyhow;

use self::args::{
    Command, ReplayCheckArgs, Selection, ALL_FLAG, DATABASE_URL_FLAG, DEFAULT_STATEMENT_TIMEOUT,
    GAME_ID_FLAG, LIMIT_FLAG, REPLAY_CHECK, SINCE_FLAG, STATEMENT_TIMEOUT_FLAG, TLS_FLAG,
};
use self::check::{check, guarded};
use self::report::Report;
use self::source::{Lookup, Source, DATABASE_ENV_VARS};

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

Exit code: {EXIT_MATCH} when every game matches, {EXIT_MISMATCH} when a game does not, {EXIT_ERROR} on any other error.

"
    );
    for (option, meaning) in options() {
        text.push_str(&format!("  {option:<OPTION_WIDTH$}{meaning}\n"));
    }
    text
}

async fn replay_check(args: &ReplayCheckArgs) -> Result<Report, anyhow::Error> {
    let source = Source::connect(&args.database, args.statement_timeout).await?;
    let mut report = Report::default();
    match &args.selection {
        Selection::Game(game_id) => match source.game(game_id).await? {
            Lookup::Missing => return Err(anyhow!("game {game_id} does not exist")),
            Lookup::NotStarted => {
                return Err(anyhow!("game {game_id} has not started, so it has no log"));
            }
            Lookup::Started(row) => report.record(game_id, guarded(|| check(&row))),
        },
        Selection::All { since, limit } => {
            let listing = source.started_games(since.as_deref(), *limit).await?;
            let listed = i64::try_from(listing.game_ids.len()).unwrap_or(i64::MAX);
            report.leave_unchecked(listing.total.saturating_sub(listed));
            for game_id in &listing.game_ids {
                // A game deleted since the listing has nothing to check.
                if let Lookup::Started(row) = source.game(game_id).await? {
                    report.record(game_id, guarded(|| check(&row)));
                }
            }
        }
    }
    Ok(report)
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
    let report = match replay_check(&args).await {
        Ok(report) => report,
        Err(error) => {
            let _ = writeln!(err, "error: {error:#}");
            return EXIT_ERROR;
        }
    };
    if let Err(error) = report.write(out) {
        let _ = writeln!(err, "error: could not write the report: {error}");
        return EXIT_ERROR;
    }
    if report.passed() {
        EXIT_MATCH
    } else {
        EXIT_MISMATCH
    }
}

#[cfg(test)]
mod tests_args;
#[cfg(test)]
mod tests_check;
#[cfg(test)]
mod tests_diff;
#[cfg(test)]
mod tests_postgres;
#[cfg(test)]
mod tests_report;
#[cfg(test)]
mod tests_run;
