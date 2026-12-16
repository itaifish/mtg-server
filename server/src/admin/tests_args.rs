use std::time::Duration;

use super::args::{
    parse, ArgsError, Command, Database, ReplayCheckArgs, Selection, ALL_FLAG, DATABASE_URL_FLAG,
    DEFAULT_STATEMENT_TIMEOUT, GAME_ID_FLAG, LIMIT_FLAG, REPLAY_CHECK, SINCE_FLAG,
    STATEMENT_TIMEOUT_FLAG, TLS_FLAG,
};

const URL: &str = "host=localhost dbname=mtg";
const GAME_ID: &str = "game-7";
const SINCE: &str = "2026-12-15";
const LIMIT: i64 = 25;
const TIMEOUT_SECS: u64 = 5;

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

fn replay_check(words: &[&str]) -> Result<ReplayCheckArgs, ArgsError> {
    let mut all = vec![REPLAY_CHECK];
    all.extend_from_slice(words);
    match parse(&args(&all))? {
        Command::ReplayCheck(parsed) => Ok(parsed),
        Command::Help => panic!("expected {REPLAY_CHECK}"),
    }
}

#[test]
fn one_game_reads_the_database_from_the_environment_by_default() {
    let parsed = replay_check(&[GAME_ID_FLAG, GAME_ID]).expect("the arguments parse");

    assert_eq!(
        parsed,
        ReplayCheckArgs {
            database: Database::Environment,
            selection: Selection::Game(GAME_ID.to_string()),
            statement_timeout: DEFAULT_STATEMENT_TIMEOUT,
        }
    );
}

#[test]
fn every_option_of_a_full_run_is_read() {
    let limit = LIMIT.to_string();
    let timeout = TIMEOUT_SECS.to_string();

    let parsed = replay_check(&[
        ALL_FLAG,
        SINCE_FLAG,
        SINCE,
        LIMIT_FLAG,
        &limit,
        DATABASE_URL_FLAG,
        URL,
        TLS_FLAG,
        STATEMENT_TIMEOUT_FLAG,
        &timeout,
    ])
    .expect("the arguments parse");

    assert_eq!(
        parsed,
        ReplayCheckArgs {
            database: Database::Url {
                url: URL.to_string(),
                tls: true,
            },
            selection: Selection::All {
                since: Some(SINCE.to_string()),
                limit: Some(LIMIT),
            },
            statement_timeout: Duration::from_secs(TIMEOUT_SECS),
        }
    );
}

#[test]
fn all_alone_has_no_filter_and_no_limit() {
    let parsed = replay_check(&[ALL_FLAG]).expect("the arguments parse");

    assert_eq!(
        parsed.selection,
        Selection::All {
            since: None,
            limit: None,
        }
    );
}

#[test]
fn help_wins_over_every_other_argument() {
    for words in [
        vec!["--help"],
        vec!["-h"],
        vec![REPLAY_CHECK, ALL_FLAG, "--help"],
    ] {
        assert_eq!(parse(&args(&words)), Ok(Command::Help), "{words:?}");
    }
}

#[test]
fn a_missing_or_unknown_command_is_refused() {
    assert_eq!(parse(&[]), Err(ArgsError::NoCommand));
    assert_eq!(
        parse(&args(&["purge"])),
        Err(ArgsError::UnknownCommand("purge".to_string()))
    );
}

#[test]
fn arguments_that_do_not_fit_together_are_refused() {
    let refused = [
        (vec![], ArgsError::NoSelection),
        (
            vec![GAME_ID_FLAG, GAME_ID, ALL_FLAG],
            ArgsError::TwoSelections,
        ),
        (
            vec![GAME_ID_FLAG, GAME_ID, SINCE_FLAG, SINCE],
            ArgsError::NeedsAll(SINCE_FLAG),
        ),
        (
            vec![GAME_ID_FLAG, GAME_ID, LIMIT_FLAG, "3"],
            ArgsError::NeedsAll(LIMIT_FLAG),
        ),
        (vec![ALL_FLAG, TLS_FLAG], ArgsError::TlsWithoutUrl),
        (vec![ALL_FLAG, ALL_FLAG], ArgsError::Repeated(ALL_FLAG)),
        (
            vec![GAME_ID_FLAG, GAME_ID, GAME_ID_FLAG, GAME_ID],
            ArgsError::Repeated(GAME_ID_FLAG),
        ),
        (
            vec![ALL_FLAG, LIMIT_FLAG],
            ArgsError::MissingValue(LIMIT_FLAG),
        ),
        (
            vec![ALL_FLAG, "--verbose"],
            ArgsError::UnknownArgument("--verbose".to_string()),
        ),
    ];
    for (words, error) in refused {
        assert_eq!(replay_check(&words), Err(error), "{words:?}");
    }
}

#[test]
fn a_limit_or_timeout_that_is_not_a_positive_whole_number_is_refused() {
    for flag in [LIMIT_FLAG, STATEMENT_TIMEOUT_FLAG] {
        for value in ["0", "-4", "2.5", "many", ""] {
            assert_eq!(
                replay_check(&[ALL_FLAG, flag, value]),
                Err(ArgsError::NotPositive {
                    flag,
                    value: value.to_string(),
                }),
                "{flag} {value:?}"
            );
        }
    }
}
