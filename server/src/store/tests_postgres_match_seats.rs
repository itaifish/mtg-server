//! Match rows that follow their lobby game, against a real Postgres. Run
//! them like the tests in `tests_postgres.rs`.

use mtg_engine::game::match_state::MatchStatus;
use mtg_engine::game::state::GameStatus;
use mtg_server_sdk::error::JoinGameError;
use mtg_server_sdk::input::{ConcedeMatchInput, LeaveGameInput};
use mtg_server_sdk::server::request::extension::Extension;
use uuid::Uuid;

use super::tests_lost_reply::{
    create, join_input, remove_match, seed, stored, stored_match, BEST_OF_THREE,
};
use super::tests_postgres::{connect, remove, store};
use crate::handlers::{concede_match, join_game, leave_game};

async fn match_exists(match_id: &str) -> bool {
    store()
        .await
        .get_match(match_id)
        .await
        .expect("read the match")
        .is_some()
}

/// Makes every save of the match fail, so that the seat sync after a join
/// fails. Returns the name to pass to `unblock_saves`.
async fn block_saves(match_id: &str) -> String {
    let name = format!("block_{}", Uuid::new_v4().simple());
    connect()
        .await
        .batch_execute(&format!(
            "CREATE FUNCTION {name}() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN
                 RAISE EXCEPTION 'match saves are blocked';
             END $$;
             CREATE TRIGGER {name} BEFORE UPDATE ON matches FOR EACH ROW
             WHEN (NEW.match_id = '{match_id}') EXECUTE FUNCTION {name}();"
        ))
        .await
        .expect("install the trigger");
    name
}

async fn unblock_saves(name: &str) {
    connect()
        .await
        .batch_execute(&format!(
            "DROP TRIGGER {name} ON matches; DROP FUNCTION {name}();"
        ))
        .await
        .expect("drop the trigger");
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_join_whose_seat_sync_fails_takes_the_seat_back() {
    let store = store().await;
    let created = create(&store, Some(BEST_OF_THREE)).await;
    let match_id = created.match_id.clone().expect("a match");
    let trigger = block_saves(&match_id).await;

    let joined = join_game(join_input(&created.game_id), Extension(store.clone())).await;

    unblock_saves(&trigger).await;
    assert!(matches!(joined, Err(JoinGameError::ServerError(_))));
    let game = stored(&created.game_id).await.expect("the game exists");
    assert_eq!(game.state.players.len(), 1);
    assert_eq!(stored_match(&match_id).await.state.seats.len(), 1);
    remove(&created.game_id).await;
    remove_match(&match_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_last_player_leaving_deletes_the_match_with_the_lobby() {
    let store = store().await;
    let created = create(&store, Some(BEST_OF_THREE)).await;
    let match_id = created.match_id.clone().expect("a match");

    leave_game(
        LeaveGameInput {
            game_id: created.game_id.clone(),
            player_id: created.player_id.clone(),
            player_token: created.player_token.clone(),
        },
        Extension(store.clone()),
    )
    .await
    .unwrap_or_else(|_| panic!("leave the game"));

    assert!(stored(&created.game_id).await.is_none());
    assert!(!match_exists(&match_id).await);
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_starting_server_deletes_a_match_whose_first_game_is_gone() {
    let first_store = store().await;
    let created = create(&first_store, Some(BEST_OF_THREE)).await;
    let match_id = created.match_id.clone().expect("a match");
    remove(&created.game_id).await;

    store().await;

    assert!(!match_exists(&match_id).await);
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn conceding_a_match_between_games_leaves_the_finished_game_alone() {
    let store = store().await;
    let created = create(&store, Some(BEST_OF_THREE)).await;
    let match_id = created.match_id.clone().expect("a match");
    let joined = join_game(join_input(&created.game_id), Extension(store.clone()))
        .await
        .unwrap_or_else(|_| panic!("join the game"));
    let mut game = stored(&created.game_id).await.expect("the game exists");
    game.state.status = GameStatus::Finished;
    let joiner = game
        .state
        .players
        .iter_mut()
        .find(|player| player.id == joined.player_id)
        .expect("the joiner is seated");
    joiner.has_lost = true;
    store.save(&game).await.unwrap();
    let finished_version = game.version + 1;

    concede_match(
        ConcedeMatchInput {
            match_id: match_id.clone(),
            player_id: created.player_id.clone(),
            player_token: created.player_token.clone(),
        },
        Extension(store.clone()),
        Extension(seed()),
    )
    .await
    .unwrap_or_else(|_| panic!("concede the match"));

    let game = stored(&created.game_id).await.expect("the game exists");
    assert_eq!(game.version, finished_version);
    assert_eq!(
        stored_match(&match_id).await.state.status(),
        MatchStatus::Finished
    );
    remove(&created.game_id).await;
    remove_match(&match_id).await;
}
