//! A run compares only the games that the build running it started.

use super::args::Selection;
use super::check::GameRow;
use super::test_games::{
    changed, intact, ran_over, started_by, MemoryGames, BUILD, EVERY_GAME, OTHER_BUILD,
};
use super::{EXIT_ERROR, EXIT_MATCH, NOTHING_COMPARED};

const PLAYED_HERE: &str = "game-1";
const STARTED_ELSEWHERE: &str = "game-2";
const STARTED_BEFORE_THE_COLUMN: &str = "game-3";
const SINCE: &str = "2026-12-01";

/// A row this build saved last whose state differs from the replay, as
/// when the engine of the build that started the game played it otherwise.
fn played_otherwise(starter: Option<&str>) -> GameRow {
    started_by(starter, changed(Some(BUILD)))
}

#[tokio::test]
async fn a_game_another_build_started_is_skipped_though_this_build_saved_it_last() {
    let games = MemoryGames::default()
        .with(PLAYED_HERE, intact(Some(BUILD)))
        .with(STARTED_ELSEWHERE, played_otherwise(Some(OTHER_BUILD)))
        .with(STARTED_BEFORE_THE_COLUMN, played_otherwise(None));

    let ran = ran_over(&games, &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
    assert_eq!(
        ran.out,
        "games checked: 1, matching: 1, mismatches: 0\n\
         skipped (started or saved by another build): 2\n"
    );
}

#[tokio::test]
async fn one_game_another_build_started_is_skipped_and_passes() {
    let games = MemoryGames::default().with(STARTED_ELSEWHERE, played_otherwise(Some(OTHER_BUILD)));

    let ran = ran_over(&games, &Selection::Game(STARTED_ELSEWHERE.to_string())).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
    assert_eq!(
        ran.out,
        "games checked: 0, matching: 0, mismatches: 0\n\
         skipped (started or saved by another build): 1\n"
    );
}

#[tokio::test]
async fn a_full_run_over_games_other_builds_started_only_is_an_error() {
    let games = MemoryGames::default()
        .with(STARTED_ELSEWHERE, played_otherwise(Some(OTHER_BUILD)))
        .with(STARTED_BEFORE_THE_COLUMN, played_otherwise(None));

    let ran = ran_over(&games, &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_ERROR);
    assert_eq!(
        ran.out,
        "games checked: 0, matching: 0, mismatches: 0\n\
         skipped (started or saved by another build): 2\n"
    );
    assert!(ran.err.contains(NOTHING_COMPARED), "{}", ran.err);
}

#[tokio::test]
async fn a_full_run_with_a_date_over_games_other_builds_started_only_passes() {
    let games = MemoryGames::default().with(STARTED_ELSEWHERE, played_otherwise(Some(OTHER_BUILD)));
    let since = Selection::All {
        since: Some(SINCE.to_string()),
        limit: None,
    };

    let ran = ran_over(&games, &since).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
}

#[tokio::test]
async fn the_limit_is_not_an_error_when_it_left_games_of_this_build_out() {
    let games = MemoryGames::default()
        .with(STARTED_ELSEWHERE, played_otherwise(Some(OTHER_BUILD)))
        .with(PLAYED_HERE, intact(Some(BUILD)));
    let newest = Selection::All {
        since: None,
        limit: Some(1),
    };

    let ran = ran_over(&games, &newest).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
}
