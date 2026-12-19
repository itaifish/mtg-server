//! The lobby purge against a real Postgres. Run it like the tests in
//! `tests_postgres.rs`.

use std::time::{Duration, SystemTime};

use mtg_engine::deck::format::Format;
use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::{GameState, GameStatus, Player, Timestamp, LOBBY_IDLE_LIMIT};
use tokio::sync::Mutex;

use super::matches::StoredMatch;
use super::tests_lost_reply::{create, remove_match, stored, BEST_OF_THREE};
use super::tests_postgres::{connect, remove, store};
use super::{GameStore, StoredGame, WriteOutcome};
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

/// A match whose game 1 is finished and whose game 2 is in the mulligans.
/// Returns the match with the ids of both games.
async fn match_in_its_second_game(store: &GameStore) -> (StoredMatch, String, String) {
    let now = Timestamp::from(SystemTime::now());
    let first = game("match game 1", GameStatus::Finished, now);
    let second = game("match game 2", GameStatus::ResolvingMulligans, now);
    let first_id = first.state.game_id.clone();
    let second_id = second.state.game_id.clone();
    let mut stored = StoredMatch::new(
        MatchState::new(
            uuid::Uuid::new_v4().to_string(),
            "purged match",
            MatchLength::BestOfThree,
            MatchSeat::new(ALICE, "Alice", MatchDeck::default()),
            first_id.clone(),
            None,
        ),
        first.tokens.clone(),
        first.format,
    );
    store
        .create_match(&first, &stored)
        .await
        .expect("create the match");
    stored.state.begin_game(second_id.clone());
    let written = store
        .save_match_with_game(&stored, &second)
        .await
        .expect("save the second game");
    assert_eq!(written, WriteOutcome::Written);
    (stored, first_id, second_id)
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

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn purging_a_later_game_of_a_match_deletes_the_match() {
    let _purging = PURGES.lock().await;
    let store = store().await;
    let (stored_match, first_id, second_id) = match_in_its_second_game(&store).await;
    let match_id = &stored_match.state.match_id;
    age(&first_id, OLDER_THAN_THE_LIMIT).await;
    age(&second_id, OLDER_THAN_THE_LIMIT).await;

    store.purge_idle_lobbies(LOBBY_IDLE_LIMIT).await.unwrap();

    assert!(stored(&second_id).await.is_none());
    assert!(store.get_match(match_id).await.unwrap().is_none());
    assert!(store.match_for_game(&first_id).await.unwrap().is_none());
    assert!(stored(&first_id).await.is_some());
    remove(&first_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_starting_server_deletes_a_match_whose_last_game_is_gone() {
    let _purging = PURGES.lock().await;
    let first_store = store().await;
    let (orphan, orphan_first_id, orphan_second_id) = match_in_its_second_game(&first_store).await;
    let (kept, kept_first_id, kept_second_id) = match_in_its_second_game(&first_store).await;
    remove(&orphan_second_id).await;

    let restarted = store().await;

    let orphan_row = restarted.get_match(&orphan.state.match_id).await.unwrap();
    let kept_row = restarted.get_match(&kept.state.match_id).await.unwrap();
    assert!(orphan_row.is_none());
    assert!(kept_row.is_some());
    for game_id in [orphan_first_id, kept_first_id, kept_second_id] {
        remove(&game_id).await;
    }
    remove_match(&kept.state.match_id).await;
}
