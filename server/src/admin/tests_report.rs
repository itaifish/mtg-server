use serde_json::json;

use super::check::Failure;
use super::diff::Difference;
use super::report::Report;

const MATCHING_GAME: &str = "game-1";
const CHANGED_GAME: &str = "game-2";
const SHORT_GAME: &str = "game-3";
const LEFT_OUT: i64 = 40;

fn written(report: &Report) -> String {
    let mut out = Vec::new();
    report.write(&mut out).expect("a vector takes every write");
    String::from_utf8(out).expect("the report is UTF-8")
}

fn mismatch() -> Failure {
    Failure::Mismatch(Difference {
        path: "players[0].life_total".to_string(),
        replayed: Some(json!(18)),
        stored: Some(json!(20)),
    })
}

#[test]
fn a_run_with_no_games_passes() {
    let report = Report::default();

    assert!(report.passed());
    assert_eq!(
        written(&report),
        "games checked: 0, matching: 0, mismatches: 0\n"
    );
}

#[test]
fn every_failure_is_listed_with_its_game_before_the_counts() {
    let mut report = Report::default();
    report.record(MATCHING_GAME, Ok(()));
    report.record(CHANGED_GAME, Err(mismatch()));
    report.record(
        SHORT_GAME,
        Err(Failure::Incomplete {
            logged: 3,
            found: 2,
        }),
    );

    assert!(!report.passed());
    assert_eq!(
        written(&report),
        "MISMATCH game-2: the replay and the stored state first differ at \
         players[0].life_total: replayed 18, stored 20\n\
         MISMATCH game-3: actions in the log: 2, actions the game row counts: 3\n\
         games checked: 3, matching: 1, mismatches: 2\n"
    );
}

#[test]
fn games_the_limit_left_out_are_counted_and_do_not_fail_the_run() {
    let mut report = Report::default();
    report.record(MATCHING_GAME, Ok(()));
    report.leave_unchecked(LEFT_OUT);

    assert!(report.passed());
    assert_eq!(
        written(&report),
        "games checked: 1, matching: 1, mismatches: 0\n\
         started games not checked: 40 (raise --limit to check them)\n"
    );
}
