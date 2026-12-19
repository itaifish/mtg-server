//! The `saved_by` column against a real Postgres. Run these like the tests
//! in `tests_postgres.rs`.

use mtg_engine::action::{GameAction, LoggedAction};

use super::saved_by::THIS_BUILD;
use super::tests_postgres::{connect, new_game, remove, store};
use super::WriteOutcome;

const OTHER_BUILD: &str = "a-build-from-before";
const ALICE: &str = "alice";

async fn saved_by(game_id: &str) -> Option<String> {
    connect()
        .await
        .query_one("SELECT saved_by FROM games WHERE game_id = $1", &[&game_id])
        .await
        .expect("read the row")
        .get(0)
}

async fn set_saved_by(game_id: &str, build: Option<&str>) {
    connect()
        .await
        .execute(
            "UPDATE games SET saved_by = $2 WHERE game_id = $1",
            &[&game_id, &build],
        )
        .await
        .expect("change the build that saved the row");
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_created_game_names_this_build() {
    let store = store().await;
    let game = new_game("Saved by");
    let game_id = game.state.game_id.clone();

    store.create(game).await.unwrap();

    assert_eq!(saved_by(&game_id).await.as_deref(), Some(THIS_BUILD));
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn every_save_of_a_row_another_build_saved_names_this_build() {
    let store = store().await;
    let mut game = new_game("Saved again");
    let game_id = game.state.game_id.clone();
    store.create(game.clone()).await.unwrap();
    let concede = LoggedAction::new(ALICE, GameAction::Concede);

    for earlier in [Some(OTHER_BUILD), None] {
        set_saved_by(&game_id, earlier).await;
        assert_eq!(store.save(&game).await.unwrap(), WriteOutcome::Written);
        game.version += 1;
        assert_eq!(saved_by(&game_id).await.as_deref(), Some(THIS_BUILD));
    }
    set_saved_by(&game_id, Some(OTHER_BUILD)).await;
    let outcome = store.save_action(&game, &concede).await.unwrap();
    assert_eq!(outcome, WriteOutcome::Written);
    assert_eq!(saved_by(&game_id).await.as_deref(), Some(THIS_BUILD));
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_save_that_loses_to_another_writer_leaves_the_build_of_the_row() {
    let store = store().await;
    let mut game = new_game("Conflict");
    let game_id = game.state.game_id.clone();
    store.create(game.clone()).await.unwrap();
    set_saved_by(&game_id, Some(OTHER_BUILD)).await;
    game.version += 1;

    assert_eq!(store.save(&game).await.unwrap(), WriteOutcome::Conflict);

    assert_eq!(saved_by(&game_id).await.as_deref(), Some(OTHER_BUILD));
    remove(&game_id).await;
}
