//! Runs `replay-check` against a real Postgres that holds games other
//! builds saved, and against one with no started game. Run these like the
//! tests in `tests_postgres.rs`.

use super::args::{ALL_FLAG, GAME_ID_FLAG, LIMIT_FLAG, SINCE_FLAG};
use super::tests_postgres::{Seeded, LONG_AGO};
use super::{EXIT_ERROR, EXIT_MATCH};

const OTHER_BUILD: &str = "a-build-from-before";

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn changed_games_that_other_builds_saved_are_skipped() {
    let seeded = Seeded::new().await;
    seeded.played_game().await;
    let other_build = seeded.played_game().await;
    let before_the_column = seeded.played_game().await;
    for (game_id, build) in [
        (&other_build, Some(OTHER_BUILD)),
        (&before_the_column, None),
    ] {
        seeded.change_stored_turn(game_id).await;
        seeded.set_saved_by(game_id, build).await;
    }

    let all = seeded.replay_check(&[ALL_FLAG]).await;
    let one = seeded.replay_check(&[GAME_ID_FLAG, &other_build]).await;

    assert_eq!(all.exit_code, EXIT_MATCH, "{}", all.err);
    assert_eq!(
        all.out,
        "games checked: 1, matching: 1, mismatches: 0\n\
         skipped (started or saved by another build): 2\n"
    );
    assert_eq!(one.exit_code, EXIT_MATCH, "{}", one.err);
    assert_eq!(
        one.out,
        "games checked: 0, matching: 0, mismatches: 0\n\
         skipped (started or saved by another build): 1\n"
    );
    seeded.drop().await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_limit_counts_only_the_games_this_build_saved() {
    let seeded = Seeded::new().await;
    seeded.played_game().await;
    seeded.played_game().await;
    let newest = seeded.played_game().await;
    seeded.set_saved_by(&newest, Some(OTHER_BUILD)).await;

    let limited = seeded.replay_check(&[ALL_FLAG, LIMIT_FLAG, "1"]).await;

    assert_eq!(limited.exit_code, EXIT_MATCH, "{}", limited.err);
    assert_eq!(
        limited.out,
        "games checked: 1, matching: 1, mismatches: 0\n\
         skipped (started or saved by another build): 1\n\
         started games not checked: 1 (raise --limit to check them)\n"
    );
    seeded.drop().await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_full_run_over_no_started_game_is_an_error_unless_it_names_a_date() {
    let seeded = Seeded::new().await;
    seeded.lobby().await;

    let all = seeded.replay_check(&[ALL_FLAG]).await;
    let since = seeded.replay_check(&[ALL_FLAG, SINCE_FLAG, LONG_AGO]).await;

    assert_eq!(all.exit_code, EXIT_ERROR);
    assert!(all.out.is_empty(), "{}", all.out);
    assert!(
        all.err
            .starts_with("error: the database holds no started game"),
        "{}",
        all.err
    );
    assert_eq!(since.exit_code, EXIT_MATCH, "{}", since.err);
    assert_eq!(since.out, "games checked: 0, matching: 0, mismatches: 0\n");
    seeded.drop().await;
}
