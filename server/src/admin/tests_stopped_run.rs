//! A full run that finds no started game, and a run that an error ends
//! part of the way through.

use super::args::{Selection, SINCE_FLAG};
use super::test_games::{
    changed, intact, ran_over, MemoryGames, BUILD, EVERY_GAME, OTHER_BUILD, READ_ERROR,
};
use super::{EXIT_ERROR, EXIT_MATCH, NOTHING_COMPARED};

const CHANGED_GAME: &str = "game-1";
const INTACT_GAME: &str = "game-2";
const UNREADABLE_GAME: &str = "game-3";
const LATER_GAME: &str = "game-4";
const SINCE: &str = "2026-12-01";

fn every_game_since() -> Selection {
    Selection::All {
        since: Some(SINCE.to_string()),
        limit: None,
    }
}

#[tokio::test]
async fn a_full_run_over_no_started_game_is_an_error() {
    let ran = ran_over(&MemoryGames::default(), &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_ERROR);
    assert!(ran.out.is_empty(), "{}", ran.out);
    assert!(
        ran.err
            .starts_with("error: the database holds no started game"),
        "{}",
        ran.err
    );
    assert!(ran.err.contains(SINCE_FLAG), "{}", ran.err);
}

#[tokio::test]
async fn a_full_run_with_a_date_over_no_started_game_passes() {
    let ran = ran_over(&MemoryGames::default(), &every_game_since()).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
    assert_eq!(ran.out, "games checked: 0, matching: 0, mismatches: 0\n");
}

#[tokio::test]
async fn a_full_run_that_skips_every_started_game_is_an_error() {
    let games = MemoryGames::default().with(CHANGED_GAME, changed(Some(OTHER_BUILD)));

    let ran = ran_over(&games, &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_ERROR);
    assert_eq!(
        ran.out,
        "games checked: 0, matching: 0, mismatches: 0\n\
         skipped (started or saved by another build): 1\n"
    );
    assert_eq!(
        ran.err,
        format!("error: {NOTHING_COMPARED} (pass {SINCE_FLAG} if that is expected)\n")
    );
}

#[tokio::test]
async fn a_full_run_with_a_date_that_skips_every_started_game_passes() {
    let games = MemoryGames::default().with(CHANGED_GAME, changed(Some(OTHER_BUILD)));

    let ran = ran_over(&games, &every_game_since()).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
    assert_eq!(
        ran.out,
        "games checked: 0, matching: 0, mismatches: 0\n\
         skipped (started or saved by another build): 1\n"
    );
}

#[tokio::test]
async fn an_error_on_a_later_game_keeps_the_results_before_it() {
    let games = MemoryGames::default()
        .with(CHANGED_GAME, changed(Some(BUILD)))
        .with(INTACT_GAME, intact(Some(BUILD)))
        .with_unreadable(UNREADABLE_GAME)
        .with(LATER_GAME, intact(Some(BUILD)));

    let ran = ran_over(&games, &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_ERROR);
    let lines: Vec<&str> = ran.out.lines().collect();
    assert_eq!(lines.len(), 3, "{}", ran.out);
    assert!(
        lines[0].starts_with(&format!("MISMATCH {CHANGED_GAME}: ")),
        "{}",
        ran.out
    );
    assert_eq!(lines[1], "games checked: 2, matching: 1, mismatches: 1");
    assert_eq!(lines[2], "listed games not reached before the error: 2");
    assert_eq!(
        ran.err,
        format!("error: could not read game {UNREADABLE_GAME}: {READ_ERROR}\n")
    );
}

#[tokio::test]
async fn an_error_on_the_first_game_writes_only_the_error() {
    let games = MemoryGames::default()
        .with_unreadable(UNREADABLE_GAME)
        .with(LATER_GAME, intact(Some(BUILD)));

    let ran = ran_over(&games, &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_ERROR);
    assert!(ran.out.is_empty(), "{}", ran.out);
    assert_eq!(
        ran.err,
        format!("error: could not read game {UNREADABLE_GAME}: {READ_ERROR}\n")
    );
}
