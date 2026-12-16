//! Runs `replay-check` against a real Postgres that holds games other
//! builds started. Run these like the tests in `tests_postgres.rs`.

use super::args::{ALL_FLAG, GAME_ID_FLAG, SINCE_FLAG};
use super::tests_postgres::{Seeded, LONG_AGO};
use super::{EXIT_ERROR, EXIT_MATCH, NOTHING_COMPARED};

const OTHER_BUILD: &str = "a-build-from-before";

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn changed_games_that_other_builds_started_are_skipped() {
    let seeded = Seeded::new().await;
    seeded.played_game().await;
    let other_build = seeded.played_game().await;
    let before_the_column = seeded.played_game().await;
    for (game_id, build) in [
        (&other_build, Some(OTHER_BUILD)),
        (&before_the_column, None),
    ] {
        seeded.change_stored_turn(game_id).await;
        seeded.set_started_by(game_id, build).await;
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
async fn a_full_run_that_skips_every_started_game_is_an_error_unless_it_names_a_date() {
    let seeded = Seeded::new().await;
    let started_elsewhere = seeded.played_game().await;
    seeded
        .set_started_by(&started_elsewhere, Some(OTHER_BUILD))
        .await;
    let skipped = "games checked: 0, matching: 0, mismatches: 0\n\
                   skipped (started or saved by another build): 1\n";

    let all = seeded.replay_check(&[ALL_FLAG]).await;
    let since = seeded.replay_check(&[ALL_FLAG, SINCE_FLAG, LONG_AGO]).await;

    assert_eq!(all.exit_code, EXIT_ERROR);
    assert_eq!(all.out, skipped);
    assert!(all.err.contains(NOTHING_COMPARED), "{}", all.err);
    assert_eq!(since.exit_code, EXIT_MATCH, "{}", since.err);
    assert_eq!(since.out, skipped);
    seeded.drop().await;
}
