//! The lobby purge against a real Postgres. Run it like the tests in
//! `tests_postgres.rs`.

use std::time::{Duration, SystemTime};

use tokio::sync::Mutex;

use super::tests_lost_reply::{create, stored, BEST_OF_THREE};
use super::tests_postgres::{connect, remove, store};
use super::StoredGame;
use crate::deck::format::Format;
use crate::game::state::{GameState, GameStatus, Player, Timestamp, LOBBY_IDLE_LIMIT};
use crate::player_tokens::PlayerTokens;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const TEST_RNG_SEED: u64 = 23;
const OLDER_THAN_THE_LIMIT: Duration = Duration::from_secs(3600);

/// A purge deletes every idle lobby in the table, so two purge tests at once
/// would delete each other's lobbies and miscount.
static PURGES: Mutex<()> = Mutex::const_new(());

fn game(name: &str, status: GameStatus, changed_at: Timestamp) -> StoredGame {
    let mut state = GameState::new(
        uuid::Uuid::new_v4().to_string(),
        name,
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        TEST_RNG_SEED,
    );
    state.status = status;
    state.timing.lobby_changed_at = Some(changed_at);
    StoredGame::new(state, PlayerTokens::default(), Format::Standard)
}

/// `purge_idle_lobbies` reads the `updated_at` column against the DB clock,
/// so the test ages it directly.
async fn age(game_id: &str, age: Duration) {
    connect()
        .await
        .execute(
            "UPDATE games SET updated_at = NOW() - make_interval(secs => $2)
             WHERE game_id = $1",
            &[&game_id, &age.as_secs_f64()],
        )
        .await
        .expect("age the test row");
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn only_lobbies_idle_past_the_limit_are_purged() {
    let _purging = PURGES.lock().await;
    let store = store().await;
    let now = SystemTime::now();
    let changed_at = Timestamp::from(now - LOBBY_IDLE_LIMIT);
    let old_lobby = game("old lobby", GameStatus::WaitingForPlayers, changed_at);
    let old_game = game("old game", GameStatus::InProgress, changed_at);
    let recent_lobby = game(
        "recent lobby",
        GameStatus::ResolvingMulligans,
        Timestamp::from(now),
    );
    let game_ids: Vec<String> = [&old_lobby, &old_game, &recent_lobby]
        .iter()
        .map(|stored| stored.state.game_id.clone())
        .collect();
    for stored in [old_lobby, old_game, recent_lobby] {
        store.create(stored).await.expect("create the game");
    }
    age(&game_ids[0], OLDER_THAN_THE_LIMIT).await;
    age(&game_ids[1], OLDER_THAN_THE_LIMIT).await;

    let purged = store
        .purge_idle_lobbies(LOBBY_IDLE_LIMIT)
        .await
        .expect("purge");

    assert!(purged >= 1, "the old lobby is purged");
    assert!(store.get(&game_ids[0]).await.expect("read").is_none());
    assert!(store.get(&game_ids[1]).await.expect("read").is_some());
    assert!(store.get(&game_ids[2]).await.expect("read").is_some());
    for game_id in game_ids {
        remove(&game_id).await;
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn purging_an_idle_lobby_deletes_its_match() {
    let _purging = PURGES.lock().await;
    let store = store().await;
    let created = create(&store, Some(BEST_OF_THREE)).await;
    let match_id = created.match_id.clone().expect("a match");
    age(&created.game_id, OLDER_THAN_THE_LIMIT).await;

    store.purge_idle_lobbies(LOBBY_IDLE_LIMIT).await.unwrap();

    assert!(stored(&created.game_id).await.is_none());
    assert!(store.get_match(&match_id).await.unwrap().is_none());
}
