//! A rematch lobby stays out of the lobby list and stops being open once
//! it has no free seat. Run the tests like the ones in
//! `store/tests_postgres.rs`.

use mtg_engine::game::state::GameStatus;

use super::tests_postgres::{create, lobby, start, SEATS};
use crate::store::tests_postgres::{connect, remove, store};
use crate::store::GameStore;

const LIST_LIMIT: i64 = 1000;
const NO_OFFSET: i64 = 0;

/// Seats players in the lobby until it has no free seat.
async fn fill(game_id: &str) {
    let seats = i32::try_from(SEATS).expect("the seat count fits the column");
    connect()
        .await
        .execute(
            "UPDATE games SET player_count = $2 WHERE game_id = $1",
            &[&game_id, &seats],
        )
        .await
        .expect("fill the lobby");
}

async fn lists(store: &GameStore, status: Option<GameStatus>, game_id: &str) -> bool {
    store
        .list(status, None, LIST_LIMIT, NO_OFFSET)
        .await
        .expect("list the games")
        .iter()
        .any(|listed| listed.game_id == game_id)
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_recorded_lobby_with_no_free_seat_gives_way_to_the_next_offer() {
    let store = store().await;
    let finished = create(&store, GameStatus::Finished).await;
    let full = lobby(&store).await;
    let next = lobby(&store).await;
    store.offer_rematch(&finished, &full, SEATS).await.unwrap();
    fill(&full).await;

    assert_eq!(store.open_rematch(&finished, SEATS).await.unwrap(), None);
    let offered = store.offer_rematch(&finished, &next, SEATS).await.unwrap();

    assert_eq!(offered.as_deref(), Some(next.as_str()));
    for game_id in [finished, full, next] {
        remove(&game_id).await;
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_recorded_rematch_lobby_is_left_out_of_the_lobby_list() {
    let store = store().await;
    let finished = create(&store, GameStatus::Finished).await;
    let offered = lobby(&store).await;
    let waiting = Some(GameStatus::WaitingForPlayers);
    assert!(lists(&store, waiting, &offered).await);
    assert!(lists(&store, None, &offered).await);

    store
        .offer_rematch(&finished, &offered, SEATS)
        .await
        .unwrap();

    assert!(!lists(&store, waiting, &offered).await);
    assert!(!lists(&store, None, &offered).await);
    for game_id in [finished, offered] {
        remove(&game_id).await;
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_rematch_that_started_is_listed_again() {
    let store = store().await;
    let finished = create(&store, GameStatus::Finished).await;
    let offered = lobby(&store).await;
    store
        .offer_rematch(&finished, &offered, SEATS)
        .await
        .unwrap();

    start(&offered).await;

    assert!(lists(&store, Some(GameStatus::InProgress), &offered).await);
    assert!(lists(&store, None, &offered).await);
    for game_id in [finished, offered] {
        remove(&game_id).await;
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_lobby_whose_finished_game_is_gone_is_listed_again() {
    let store = store().await;
    let finished = create(&store, GameStatus::Finished).await;
    let offered = lobby(&store).await;
    store
        .offer_rematch(&finished, &offered, SEATS)
        .await
        .unwrap();

    remove(&finished).await;

    assert!(lists(&store, Some(GameStatus::WaitingForPlayers), &offered).await);
    remove(&offered).await;
}
