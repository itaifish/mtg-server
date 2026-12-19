//! The rematch table against a real Postgres. Run the tests like the ones
//! in `store/tests_postgres.rs`.

use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, GameStatus, Player};
use uuid::Uuid;

use crate::player_tokens::PlayerTokens;
use crate::store::tests_postgres::{connect, remove, store};
use crate::store::{GameStore, StoredGame};

const ALICE: &str = "alice";
const TEST_RNG_SEED: u64 = 41;
pub(super) const SEATS: usize = 2;

pub(super) async fn create(store: &GameStore, status: GameStatus) -> String {
    let mut state = GameState::new(
        Uuid::new_v4().to_string(),
        "Rematch",
        vec![Player::new(ALICE, "Alice")],
        TEST_RNG_SEED,
    );
    state.status = status;
    let game_id = state.game_id.clone();
    store
        .create(StoredGame::new(
            state,
            PlayerTokens::default(),
            Format::Standard,
        ))
        .await
        .expect("create the game");
    game_id
}

pub(super) async fn lobby(store: &GameStore) -> String {
    create(store, GameStatus::WaitingForPlayers).await
}

pub(super) async fn start(game_id: &str) {
    connect()
        .await
        .execute(
            "UPDATE games SET status = 'InProgress' WHERE game_id = $1",
            &[&game_id],
        )
        .await
        .expect("start the lobby");
}

async fn pairing_exists(finished_id: &str) -> bool {
    connect()
        .await
        .query_opt(
            "SELECT 1 FROM rematches WHERE finished_game_id = $1",
            &[&finished_id],
        )
        .await
        .expect("read the pairing")
        .is_some()
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_first_offered_lobby_is_the_one_both_players_get() {
    let store = store().await;
    let finished = create(&store, GameStatus::Finished).await;
    let first = lobby(&store).await;
    let second = lobby(&store).await;

    assert_eq!(store.open_rematch(&finished, SEATS).await.unwrap(), None);
    let offered_first = store.offer_rematch(&finished, &first, SEATS).await.unwrap();
    let offered_second = store
        .offer_rematch(&finished, &second, SEATS)
        .await
        .unwrap();
    let offered_again = store.offer_rematch(&finished, &first, SEATS).await.unwrap();

    assert_eq!(offered_first.as_deref(), Some(first.as_str()));
    assert_eq!(offered_second.as_deref(), Some(first.as_str()));
    assert_eq!(offered_again.as_deref(), Some(first.as_str()));
    assert_eq!(
        store
            .open_rematch(&finished, SEATS)
            .await
            .unwrap()
            .as_deref(),
        Some(first.as_str())
    );
    for game_id in [finished, first, second] {
        remove(&game_id).await;
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_recorded_lobby_that_is_gone_gives_way_to_the_next_offer() {
    let store = store().await;
    let finished = create(&store, GameStatus::Finished).await;
    let gone = lobby(&store).await;
    let next = lobby(&store).await;
    store.offer_rematch(&finished, &gone, SEATS).await.unwrap();
    remove(&gone).await;

    assert_eq!(store.open_rematch(&finished, SEATS).await.unwrap(), None);
    let offered = store.offer_rematch(&finished, &next, SEATS).await.unwrap();

    assert_eq!(offered.as_deref(), Some(next.as_str()));
    for game_id in [finished, next] {
        remove(&game_id).await;
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_recorded_lobby_that_started_gives_way_to_the_next_offer() {
    let store = store().await;
    let finished = create(&store, GameStatus::Finished).await;
    let started = lobby(&store).await;
    let next = lobby(&store).await;
    store
        .offer_rematch(&finished, &started, SEATS)
        .await
        .unwrap();
    start(&started).await;

    assert_eq!(store.open_rematch(&finished, SEATS).await.unwrap(), None);
    let offered = store.offer_rematch(&finished, &next, SEATS).await.unwrap();

    assert_eq!(offered.as_deref(), Some(next.as_str()));
    for game_id in [finished, started, next] {
        remove(&game_id).await;
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_pairing_is_deleted_with_its_finished_game() {
    let store = store().await;
    let finished = create(&store, GameStatus::Finished).await;
    let offered = lobby(&store).await;
    store
        .offer_rematch(&finished, &offered, SEATS)
        .await
        .unwrap();

    remove(&finished).await;

    assert!(!pairing_exists(&finished).await);
    remove(&offered).await;
}
