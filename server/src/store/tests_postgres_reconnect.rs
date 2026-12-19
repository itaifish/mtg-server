//! Tests that a dropped Postgres connection is rebuilt on the next request.

use std::time::Duration;

use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, Player};
use tokio::time::{sleep, timeout};

use super::tests_postgres::{connect, db, remove, store};
use super::{GameStore, StoredGame};
use crate::player_tokens::PlayerTokens;

const TEST_RNG_SEED: u64 = 29;
const CLOSE_WAIT: Duration = Duration::from_secs(5);
const CLOSE_POLL_INTERVAL: Duration = Duration::from_millis(25);
const HEALTH_TIMEOUT: Duration = Duration::from_secs(1);

fn game() -> StoredGame {
    let state = GameState::new(
        uuid::Uuid::new_v4().to_string(),
        "Reconnect",
        vec![Player::new("alice", "Alice")],
        TEST_RNG_SEED,
    );
    StoredGame::new(state, PlayerTokens::default(), Format::Standard)
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_store_reconnects_after_its_backend_is_terminated() {
    store().await;
    let db = db().await;
    let store = GameStore::new(db.clone()).await.unwrap();
    let game = game();
    let game_id = game.state.game_id.clone();
    store.create(game).await.unwrap();

    let backend_pid = db.backend_pid().await.unwrap();
    let admin = connect().await;
    let terminated: bool = admin
        .query_one("SELECT pg_terminate_backend($1)", &[&backend_pid])
        .await
        .unwrap()
        .get(0);
    assert!(terminated);

    timeout(CLOSE_WAIT, async {
        while !db.connection_is_closed().await {
            sleep(CLOSE_POLL_INTERVAL).await;
        }
    })
    .await
    .expect("the terminated connection is closed");

    store.forget(&game_id);
    let loaded = store.get(&game_id).await.unwrap().expect("game exists");
    assert_eq!(loaded.state.game_id, game_id);

    timeout(HEALTH_TIMEOUT, store.health_check())
        .await
        .expect("the health check does not time out")
        .expect("the health check succeeds");

    remove(&game_id).await;
}
