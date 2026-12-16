use super::args::{ALL_FLAG, REPLAY_CHECK, SINCE_FLAG};
use super::source::{environment_names_database, DATABASE_ENV_VARS};
use super::{run, usage, EXIT_ERROR, EXIT_MATCH};

const UNKNOWN_FLAG: &str = "--delete";

pub(super) struct Ran {
    pub exit_code: u8,
    pub out: String,
    pub err: String,
}

pub(super) async fn ran(words: &[&str]) -> Ran {
    let args: Vec<String> = words.iter().map(|word| (*word).to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit_code = run(&args, &mut out, &mut err).await;
    Ran {
        exit_code,
        out: String::from_utf8(out).expect("the output is UTF-8"),
        err: String::from_utf8(err).expect("the errors are UTF-8"),
    }
}

#[tokio::test]
async fn help_prints_the_usage_and_succeeds() {
    let ran = ran(&["--help"]).await;

    assert_eq!(ran.exit_code, EXIT_MATCH);
    assert_eq!(ran.out, usage());
    assert!(ran.err.is_empty(), "{}", ran.err);
}

#[tokio::test]
async fn wrong_arguments_print_the_reason_and_the_usage_and_fail() {
    let ran = ran(&[REPLAY_CHECK, ALL_FLAG, UNKNOWN_FLAG]).await;

    assert_eq!(ran.exit_code, EXIT_ERROR);
    assert!(ran.out.is_empty(), "{}", ran.out);
    assert!(
        ran.err
            .starts_with(&format!("error: unknown argument {UNKNOWN_FLAG:?}")),
        "{}",
        ran.err
    );
    assert!(ran.err.ends_with(&usage()), "{}", ran.err);
}

#[test]
fn the_usage_names_the_command_and_every_option_on_one_line_each() {
    let usage = usage();

    assert!(usage.contains(REPLAY_CHECK), "{usage}");
    let since_lines = usage
        .lines()
        .filter(|line| line.trim_start().starts_with(SINCE_FLAG))
        .count();
    assert_eq!(since_lines, 1, "{usage}");
    for name in DATABASE_ENV_VARS {
        assert!(usage.contains(name), "{usage}");
    }
}

#[test]
fn the_environment_names_a_database_when_either_variable_is_set() {
    for name in DATABASE_ENV_VARS {
        assert!(environment_names_database(|asked| asked == name), "{name}");
    }
    assert!(!environment_names_database(|_| false));
}
