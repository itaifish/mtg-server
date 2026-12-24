//! The bot driver lease against a real Postgres. Run these like the tests
//! in `tests_postgres.rs`.

use std::time::Duration;

use super::tests_postgres::{connect, new_game, remove, store};

const FIRST_TASK: &str = "first-task";
const SECOND_TASK: &str = "second-task";
const LEASE: Duration = Duration::from_secs(60);
const MISSING_GAME: &str = "no-such-game";

/// Moves the game's lease into the past, as when its task stopped renewing
/// it.
pub(crate) async fn expire_lease(game_id: &str) {
    connect()
        .await
        .execute(
            "UPDATE games SET bot_driver_until = NOW() - INTERVAL '1 second' WHERE game_id = $1",
            &[&game_id],
        )
        .await
        .expect("move the lease into the past");
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn one_task_holds_the_lease_until_it_releases_it() {
    let store = store().await;
    let game = new_game("Bot driver lease");
    let game_id = game.state.game_id.clone();
    store.create(game).await.unwrap();

    assert!(store
        .claim_bot_driver(&game_id, FIRST_TASK, LEASE)
        .await
        .unwrap());
    assert!(!store
        .claim_bot_driver(&game_id, SECOND_TASK, LEASE)
        .await
        .unwrap());
    assert!(store
        .claim_bot_driver(&game_id, FIRST_TASK, LEASE)
        .await
        .unwrap());

    store
        .release_bot_driver(&game_id, SECOND_TASK)
        .await
        .unwrap();
    assert!(!store
        .claim_bot_driver(&game_id, SECOND_TASK, LEASE)
        .await
        .unwrap());

    store
        .release_bot_driver(&game_id, FIRST_TASK)
        .await
        .unwrap();
    assert!(store
        .claim_bot_driver(&game_id, SECOND_TASK, LEASE)
        .await
        .unwrap());

    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_lease_that_ran_out_goes_to_the_next_task() {
    let store = store().await;
    let game = new_game("Bot driver lease runs out");
    let game_id = game.state.game_id.clone();
    store.create(game).await.unwrap();
    assert!(store
        .claim_bot_driver(&game_id, FIRST_TASK, LEASE)
        .await
        .unwrap());

    expire_lease(&game_id).await;

    assert!(store
        .claim_bot_driver(&game_id, SECOND_TASK, LEASE)
        .await
        .unwrap());
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn no_task_claims_a_game_that_is_gone() {
    let store = store().await;

    assert!(!store
        .claim_bot_driver(MISSING_GAME, FIRST_TASK, LEASE)
        .await
        .unwrap());
}
