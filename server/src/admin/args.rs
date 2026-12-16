use std::time::Duration;

use thiserror::Error;

pub const REPLAY_CHECK: &str = "replay-check";
pub const DATABASE_URL_FLAG: &str = "--database-url";
pub const TLS_FLAG: &str = "--tls";
pub const GAME_ID_FLAG: &str = "--game-id";
pub const ALL_FLAG: &str = "--all";
pub const SINCE_FLAG: &str = "--since";
pub const LIMIT_FLAG: &str = "--limit";
pub const STATEMENT_TIMEOUT_FLAG: &str = "--statement-timeout-secs";
const HELP_FLAGS: [&str; 2] = ["--help", "-h"];
pub const DEFAULT_STATEMENT_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    ReplayCheck(ReplayCheckArgs),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ReplayCheckArgs {
    pub database: Database,
    pub selection: Selection,
    pub statement_timeout: Duration,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Database {
    Url {
        url: String,
        tls: bool,
    },
    /// The variables the server reads its database from.
    Environment,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Selection {
    Game(String),
    All {
        /// Passed to Postgres as a `timestamptz`.
        since: Option<String>,
        limit: Option<i64>,
    },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ArgsError {
    #[error("name a command: {REPLAY_CHECK}")]
    NoCommand,
    #[error("unknown command {0:?}")]
    UnknownCommand(String),
    #[error("unknown argument {0:?}")]
    UnknownArgument(String),
    #[error("{0} was given twice")]
    Repeated(&'static str),
    #[error("{0} needs a value")]
    MissingValue(&'static str),
    #[error("{flag} needs a whole number above zero, not {value:?}")]
    NotPositive { flag: &'static str, value: String },
    #[error("pass one of {GAME_ID_FLAG} and {ALL_FLAG}")]
    NoSelection,
    #[error("{GAME_ID_FLAG} and {ALL_FLAG} cannot be combined")]
    TwoSelections,
    #[error("{0} applies only with {ALL_FLAG}")]
    NeedsAll(&'static str),
    #[error("{TLS_FLAG} applies only with {DATABASE_URL_FLAG}")]
    TlsWithoutUrl,
}

#[derive(Default)]
struct Flags {
    database_url: Option<String>,
    tls: bool,
    game_id: Option<String>,
    all: bool,
    since: Option<String>,
    limit: Option<String>,
    statement_timeout: Option<String>,
}

impl Flags {
    fn value_slot(&mut self, flag: &str) -> Option<(&'static str, &mut Option<String>)> {
        match flag {
            DATABASE_URL_FLAG => Some((DATABASE_URL_FLAG, &mut self.database_url)),
            GAME_ID_FLAG => Some((GAME_ID_FLAG, &mut self.game_id)),
            SINCE_FLAG => Some((SINCE_FLAG, &mut self.since)),
            LIMIT_FLAG => Some((LIMIT_FLAG, &mut self.limit)),
            STATEMENT_TIMEOUT_FLAG => Some((STATEMENT_TIMEOUT_FLAG, &mut self.statement_timeout)),
            _ => None,
        }
    }

    fn switch_slot(&mut self, flag: &str) -> Option<(&'static str, &mut bool)> {
        match flag {
            TLS_FLAG => Some((TLS_FLAG, &mut self.tls)),
            ALL_FLAG => Some((ALL_FLAG, &mut self.all)),
            _ => None,
        }
    }
}

/// Parses the arguments after the program name.
pub fn parse(args: &[String]) -> Result<Command, ArgsError> {
    if args.iter().any(|arg| HELP_FLAGS.contains(&arg.as_str())) {
        return Ok(Command::Help);
    }
    let (command, rest) = args.split_first().ok_or(ArgsError::NoCommand)?;
    if command != REPLAY_CHECK {
        return Err(ArgsError::UnknownCommand(command.clone()));
    }
    replay_check_args(read_flags(rest)?).map(Command::ReplayCheck)
}

fn read_flags(args: &[String]) -> Result<Flags, ArgsError> {
    let mut flags = Flags::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if let Some((flag, slot)) = flags.value_slot(arg) {
            if slot.is_some() {
                return Err(ArgsError::Repeated(flag));
            }
            let value = args.next().ok_or(ArgsError::MissingValue(flag))?;
            *slot = Some(value.clone());
        } else if let Some((flag, slot)) = flags.switch_slot(arg) {
            if *slot {
                return Err(ArgsError::Repeated(flag));
            }
            *slot = true;
        } else {
            return Err(ArgsError::UnknownArgument(arg.clone()));
        }
    }
    Ok(flags)
}

fn replay_check_args(flags: Flags) -> Result<ReplayCheckArgs, ArgsError> {
    let database = match (flags.database_url, flags.tls) {
        (Some(url), tls) => Database::Url { url, tls },
        (None, false) => Database::Environment,
        (None, true) => return Err(ArgsError::TlsWithoutUrl),
    };
    let limit = flags
        .limit
        .map(|value| positive(LIMIT_FLAG, value))
        .transpose()?;
    let selection = match (flags.game_id, flags.all) {
        (Some(_), true) => return Err(ArgsError::TwoSelections),
        (None, false) => return Err(ArgsError::NoSelection),
        (Some(_), false) if flags.since.is_some() => {
            return Err(ArgsError::NeedsAll(SINCE_FLAG));
        }
        (Some(_), false) if limit.is_some() => return Err(ArgsError::NeedsAll(LIMIT_FLAG)),
        (Some(game_id), false) => Selection::Game(game_id),
        (None, true) => Selection::All {
            since: flags.since,
            limit,
        },
    };
    let statement_timeout = flags
        .statement_timeout
        .map(|value| positive(STATEMENT_TIMEOUT_FLAG, value))
        .transpose()?
        .map_or(DEFAULT_STATEMENT_TIMEOUT, |secs| {
            Duration::from_secs(secs.unsigned_abs())
        });
    Ok(ReplayCheckArgs {
        database,
        selection,
        statement_timeout,
    })
}

fn positive(flag: &'static str, value: String) -> Result<i64, ArgsError> {
    match value.parse::<i64>() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(ArgsError::NotPositive { flag, value }),
    }
}
