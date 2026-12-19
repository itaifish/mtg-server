//! Tests of the action log against a real Postgres. Run them like the
//! tests in `tests_postgres.rs`.

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{AutoPassMode, GameState, GameStatus, Player};
use mtg_engine::replay::replay;
use uuid::Uuid;

use super::tests_postgres::{connect, remove, store};
use super::{StoredGame, WriteOutcome};
use crate::player_tokens::PlayerTokens;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const TEST_RNG_SEED: u64 = 17;

fn game_with_status(status: GameStatus) -> StoredGame {
    let mut state = GameState::new(
        Uuid::new_v4().to_string(),
        "Action log",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        TEST_RNG_SEED,
    );
    state.status = status;
    StoredGame::new(state, PlayerTokens::default(), Format::Standard)
}

fn auto_pass(player_id: &str) -> LoggedAction {
    LoggedAction::new(
        player_id,
        GameAction::SetAutoPass {
            mode: AutoPassMode::default(),
        },
    )
}

/// Applies `action` to a copy of `game` the way a request handler does.
fn acted(game: &StoredGame, action: &LoggedAction) -> StoredGame {
    let mut next = game.clone();
    action
        .apply(&mut next.state)
        .expect("the engine accepts it");
    next
}

async fn logged_rows(game_id: &str) -> i64 {
    connect()
        .await
        .query_one(
            "SELECT COUNT(*) FROM game_actions WHERE game_id = $1",
            &[&game_id],
        )
        .await
        .expect("count the log")
        .get(0)
}

fn as_json(state: &GameState) -> serde_json::Value {
    serde_json::to_value(state).expect("the state serializes")
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn an_action_commits_with_its_save_and_replays_to_the_stored_state() {
    let writer = store().await;
    let game = game_with_status(GameStatus::InProgress);
    let game_id = game.state.game_id.clone();
    writer.create(game.clone()).await.unwrap();
    let pass = auto_pass(ALICE);
    let concede = LoggedAction::new(BOB, GameAction::Concede);

    let first = acted(&game, &pass);
    assert_eq!(
        writer.save_action(&first, &pass).await.unwrap(),
        WriteOutcome::Written
    );
    let read = writer.get(&game_id).await.unwrap().expect("game exists");
    let second = acted(&read, &concede);
    assert_eq!(
        writer.save_action(&second, &concede).await.unwrap(),
        WriteOutcome::Written
    );

    let log = writer
        .game_log(&game_id)
        .await
        .unwrap()
        .expect("game started");
    assert_eq!(as_json(&log.starting_state), as_json(&game.state));
    assert_eq!(log.actions.len(), 2);
    let stored = store().await.get(&game_id).await.unwrap().unwrap();
    assert_eq!(stored.state.status, GameStatus::Finished);
    assert_eq!(
        as_json(&replay(&log).expect("the log replays")),
        as_json(&stored.state)
    );
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_version_conflict_appends_nothing_and_keeps_the_state() {
    let writer = store().await;
    let game = game_with_status(GameStatus::InProgress);
    let game_id = game.state.game_id.clone();
    writer.create(game.clone()).await.unwrap();
    let winner = auto_pass(ALICE);
    let loser = LoggedAction::new(BOB, GameAction::Concede);

    let won = acted(&game, &winner);
    assert_eq!(
        writer.save_action(&won, &winner).await.unwrap(),
        WriteOutcome::Written
    );
    let stale = acted(&game, &loser);
    assert_eq!(
        writer.save_action(&stale, &loser).await.unwrap(),
        WriteOutcome::Conflict
    );

    assert_eq!(logged_rows(&game_id).await, 1);
    let stored = store().await.get(&game_id).await.unwrap().unwrap();
    assert_eq!(stored.state.status, GameStatus::InProgress);
    assert_eq!(as_json(&stored.state), as_json(&won.state));
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_first_started_save_is_the_snapshot_and_earlier_actions_are_not_logged() {
    let writer = store().await;
    let game = game_with_status(GameStatus::ResolvingMulligans);
    let game_id = game.state.game_id.clone();
    writer.create(game.clone()).await.unwrap();
    assert!(writer.game_log(&game_id).await.unwrap().is_none());

    let pregame = auto_pass(ALICE);
    let mut started = acted(&game, &pregame);
    started.state.status = GameStatus::InProgress;
    writer.save_action(&started, &pregame).await.unwrap();
    let read = writer.get(&game_id).await.unwrap().unwrap();
    let after_start = auto_pass(BOB);
    let next = acted(&read, &after_start);
    writer.save_action(&next, &after_start).await.unwrap();

    let log = writer
        .game_log(&game_id)
        .await
        .unwrap()
        .expect("game started");
    assert_eq!(as_json(&log.starting_state), as_json(&started.state));
    assert_eq!(log.actions.len(), 1);
    assert_eq!(log.actions[0].player_id, BOB);
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn deleting_a_game_deletes_its_log() {
    let writer = store().await;
    let game = game_with_status(GameStatus::InProgress);
    let game_id = game.state.game_id.clone();
    writer.create(game.clone()).await.unwrap();
    let pass = auto_pass(ALICE);
    writer
        .save_action(&acted(&game, &pass), &pass)
        .await
        .unwrap();
    let version = writer.get(&game_id).await.unwrap().unwrap().version;

    assert_eq!(
        writer.delete(&game_id, version).await.unwrap(),
        WriteOutcome::Written
    );

    assert_eq!(logged_rows(&game_id).await, 0);
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn of_two_racing_saves_one_commits_with_its_action() {
    let first_store = store().await;
    let second_store = store().await;
    let game = game_with_status(GameStatus::InProgress);
    let game_id = game.state.game_id.clone();
    first_store.create(game.clone()).await.unwrap();
    let pass = auto_pass(ALICE);
    let concede = LoggedAction::new(BOB, GameAction::Concede);
    let passed = acted(&game, &pass);
    let conceded = acted(&game, &concede);

    let (first, second) = tokio::join!(
        first_store.save_action(&passed, &pass),
        second_store.save_action(&conceded, &concede),
    );

    let outcomes = [first.unwrap(), second.unwrap()];
    assert_eq!(
        outcomes
            .iter()
            .filter(|outcome| **outcome == WriteOutcome::Written)
            .count(),
        1
    );
    let log = store().await.game_log(&game_id).await.unwrap().unwrap();
    let stored = store().await.get(&game_id).await.unwrap().unwrap();
    assert_eq!(log.actions.len(), 1);
    assert_eq!(
        as_json(&replay(&log).expect("the log replays")),
        as_json(&stored.state)
    );
    remove(&game_id).await;
}

/// Checks every game that the server logged, such as the games the
/// integration tests play.
#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn every_logged_game_in_the_database_replays_to_its_stored_state() {
    let reader = store().await;
    let rows = connect()
        .await
        .query(
            "SELECT game_id FROM games WHERE starting_state IS NOT NULL",
            &[],
        )
        .await
        .unwrap();
    let mut mismatches = vec![];
    for row in &rows {
        let game_id: String = row.get(0);
        let Some(log) = reader.game_log(&game_id).await.unwrap() else {
            continue;
        };
        let Some(stored) = reader.get(&game_id).await.unwrap() else {
            continue;
        };
        let replayed = replay(&log).map(|state| as_json(&state));
        if replayed.as_ref().ok() != Some(&as_json(&stored.state)) {
            mismatches.push((game_id, replayed.err().map(|error| error.to_string())));
        }
    }
    println!("{} logged games checked", rows.len());
    assert!(
        mismatches.is_empty(),
        "games that did not replay: {mismatches:?}"
    );
}
