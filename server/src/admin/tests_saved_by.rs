//! A run compares only the games that the build running it saved last.

use super::args::Selection;
use super::test_games::{changed, intact, ran_over, MemoryGames, BUILD, EVERY_GAME, OTHER_BUILD};
use super::{EXIT_ERROR, EXIT_MATCH, EXIT_MISMATCH, NOTHING_COMPARED};

const SAVED_HERE: &str = "game-1";
const SAVED_ELSEWHERE: &str = "game-2";
const SAVED_BEFORE_THE_COLUMN: &str = "game-3";

#[tokio::test]
async fn a_full_run_skips_the_games_another_build_saved_and_passes() {
    let games = MemoryGames::default()
        .with(SAVED_HERE, intact(Some(BUILD)))
        .with(SAVED_ELSEWHERE, changed(Some(OTHER_BUILD)))
        .with(SAVED_BEFORE_THE_COLUMN, changed(None));

    let ran = ran_over(&games, &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
    assert_eq!(
        ran.out,
        "games checked: 1, matching: 1, mismatches: 0\n\
         skipped (started or saved by another build): 2\n"
    );
    assert!(ran.err.is_empty(), "{}", ran.err);
}

#[tokio::test]
async fn a_changed_game_this_build_saved_fails_the_run_beside_skipped_games() {
    let games = MemoryGames::default()
        .with(SAVED_HERE, changed(Some(BUILD)))
        .with(SAVED_ELSEWHERE, changed(Some(OTHER_BUILD)));

    let ran = ran_over(&games, &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_MISMATCH, "{}", ran.err);
    let lines: Vec<&str> = ran.out.lines().collect();
    assert_eq!(lines.len(), 3, "{}", ran.out);
    assert!(
        lines[0].starts_with(&format!("MISMATCH {SAVED_HERE}: ")),
        "{}",
        ran.out
    );
    assert_eq!(lines[1], "games checked: 1, matching: 0, mismatches: 1");
    assert_eq!(lines[2], "skipped (started or saved by another build): 1");
}

#[tokio::test]
async fn one_game_another_build_saved_is_skipped() {
    let games = MemoryGames::default().with(SAVED_ELSEWHERE, changed(Some(OTHER_BUILD)));

    let ran = ran_over(&games, &Selection::Game(SAVED_ELSEWHERE.to_string())).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
    assert_eq!(
        ran.out,
        "games checked: 0, matching: 0, mismatches: 0\n\
         skipped (started or saved by another build): 1\n"
    );
}

#[tokio::test]
async fn a_game_another_build_saved_after_the_listing_is_skipped() {
    let games =
        MemoryGames::default().with_saved_since_listed(SAVED_ELSEWHERE, changed(Some(OTHER_BUILD)));

    let ran = ran_over(&games, &EVERY_GAME).await;

    assert_eq!(ran.exit_code, EXIT_ERROR);
    assert!(ran.err.contains(NOTHING_COMPARED), "{}", ran.err);
    assert_eq!(
        ran.out,
        "games checked: 0, matching: 0, mismatches: 0\n\
         skipped (started or saved by another build): 1\n"
    );
}

#[tokio::test]
async fn the_limit_counts_only_the_games_this_build_saved() {
    let games = MemoryGames::default()
        .with(SAVED_ELSEWHERE, changed(Some(OTHER_BUILD)))
        .with(SAVED_HERE, intact(Some(BUILD)))
        .with(SAVED_BEFORE_THE_COLUMN, intact(Some(BUILD)));
    let newest = Selection::All {
        since: None,
        limit: Some(1),
    };

    let ran = ran_over(&games, &newest).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
    assert_eq!(
        ran.out,
        "games checked: 1, matching: 1, mismatches: 0\n\
         skipped (started or saved by another build): 1\n\
         started games not checked: 1 (raise --limit to check them)\n"
    );
}
