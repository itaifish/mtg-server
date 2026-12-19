//! The `started_by` column against a real Postgres. Run these like the
//! tests in `tests_postgres.rs`.

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::GameStatus;
use uuid::Uuid;

use super::matches::StoredMatch;
use super::saved_by::THIS_BUILD;
use super::tests_postgres::{connect, new_game, remove, store};
use super::{StoredGame, WriteOutcome};

const OTHER_BUILD: &str = "a-build-from-before";
const ALICE: &str = "alice";

async fn started_by(game_id: &str) -> Option<String> {
    connect()
        .await
        .query_one(
            "SELECT started_by FROM games WHERE game_id = $1",
            &[&game_id],
        )
        .await
        .expect("read the row")
        .get(0)
}

async fn saved_by(game_id: &str) -> Option<String> {
    connect()
        .await
        .query_one("SELECT saved_by FROM games WHERE game_id = $1", &[&game_id])
        .await
        .expect("read the row")
        .get(0)
}

fn match_of(game: &StoredGame) -> StoredMatch {
    let state = MatchState::new(
        Uuid::new_v4().to_string(),
        "Match",
        MatchLength::BestOfThree,
        MatchSeat::new(ALICE, "Alice", MatchDeck::default()),
        game.state.game_id.clone(),
        None,
    );
    StoredMatch::new(state, game.tokens.clone(), game.format)
}

async fn set_started_by(game_id: &str, build: Option<&str>) {
    connect()
        .await
        .execute(
            "UPDATE games SET started_by = $2 WHERE game_id = $1",
            &[&game_id, &build],
        )
        .await
        .expect("change the build that started the game");
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_lobby_names_no_build_until_the_save_that_starts_the_game() {
    let store = store().await;
    let mut game = new_game("Started by");
    let game_id = game.state.game_id.clone();
    store.create(game.clone()).await.unwrap();
    assert_eq!(store.save(&game).await.unwrap(), WriteOutcome::Written);
    game.version += 1;
    assert_eq!(started_by(&game_id).await, None);

    game.state.status = GameStatus::InProgress;
    assert_eq!(store.save(&game).await.unwrap(), WriteOutcome::Written);

    assert_eq!(started_by(&game_id).await.as_deref(), Some(THIS_BUILD));
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_game_created_after_its_start_names_this_build() {
    let store = store().await;
    let mut game = new_game("Created started");
    game.state.status = GameStatus::InProgress;
    let game_id = game.state.game_id.clone();

    store.create(game).await.unwrap();

    assert_eq!(started_by(&game_id).await.as_deref(), Some(THIS_BUILD));
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn later_saves_keep_the_build_that_started_the_game() {
    let store = store().await;
    let mut game = new_game("Started elsewhere");
    game.state.status = GameStatus::InProgress;
    let game_id = game.state.game_id.clone();
    store.create(game.clone()).await.unwrap();
    let concede = LoggedAction::new(ALICE, GameAction::Concede);

    for earlier in [Some(OTHER_BUILD), None] {
        set_started_by(&game_id, earlier).await;
        assert_eq!(store.save(&game).await.unwrap(), WriteOutcome::Written);
        game.version += 1;
        assert_eq!(started_by(&game_id).await.as_deref(), earlier);
    }
    let outcome = store.save_action(&game, &concede).await.unwrap();
    assert_eq!(outcome, WriteOutcome::Written);
    assert_eq!(started_by(&game_id).await, None);
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_game_inserted_with_its_match_names_this_build() {
    let store = store().await;
    let lobby = new_game("Match lobby");
    let mut started = new_game("Match game");
    started.state.status = GameStatus::InProgress;

    for (game, starter) in [(lobby, None), (started, Some(THIS_BUILD))] {
        let game_id = game.state.game_id.clone();
        store.create_match(&game, &match_of(&game)).await.unwrap();

        assert_eq!(saved_by(&game_id).await.as_deref(), Some(THIS_BUILD));
        assert_eq!(started_by(&game_id).await.as_deref(), starter);
        store.delete(&game_id, game.version).await.unwrap();
    }
}
