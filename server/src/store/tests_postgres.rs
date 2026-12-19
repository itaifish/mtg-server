//! Tests against a real Postgres. Run them with
//! `MTG_TEST_DATABASE_URL="host=localhost port=5432 user=mtg_admin password=localdev dbname=mtg" cargo test -- --ignored`.

use std::env;
use std::sync::Arc;

use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, Player};
use tokio::sync::OnceCell;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

use super::{GameStore, StoredGame, UnreadableGame, WriteOutcome};
use crate::player_tokens::PlayerTokens;
use crate::reconnect::Db;

const DATABASE_URL_ENV_VAR: &str = "MTG_TEST_DATABASE_URL";
const TEST_RNG_SEED: u64 = 11;
const LIST_LIMIT: i64 = 10;
const NO_OFFSET: i64 = 0;
const UNREADABLE_STATE: &str = r#"{"not": "a game"}"#;

static SCHEMA: OnceCell<()> = OnceCell::const_new();

fn database_url() -> String {
    env::var(DATABASE_URL_ENV_VAR).unwrap_or_else(|_| panic!("{DATABASE_URL_ENV_VAR} must be set"))
}

pub(super) async fn connect() -> Client {
    let url = database_url();
    let (client, connection) = tokio_postgres::connect(&url, NoTls)
        .await
        .expect("connect to the test database");
    tokio::spawn(connection);
    client
}

pub(super) async fn db() -> Db {
    Db::connect_url(&database_url())
        .await
        .expect("connect to the test database")
}

/// A store with an empty cache, like a second server task on the same DB.
pub(super) async fn store() -> Arc<GameStore> {
    // Two tests creating the table at once can collide in the catalog.
    SCHEMA
        .get_or_init(|| async {
            GameStore::new(db().await).await.expect("create the schema");
        })
        .await;
    GameStore::new(db().await).await.expect("create the store")
}

pub(super) fn new_game(name: &str) -> StoredGame {
    let state = GameState::new(
        Uuid::new_v4().to_string(),
        name,
        vec![Player::new("alice", "Alice")],
        TEST_RNG_SEED,
    );
    StoredGame::new(state, PlayerTokens::default(), Format::Standard)
}

pub(super) async fn remove(game_id: &str) {
    connect()
        .await
        .execute("DELETE FROM games WHERE game_id = $1", &[&game_id])
        .await
        .expect("delete the test game");
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_read_sees_a_save_made_by_another_store() {
    let writer = store().await;
    let reader = store().await;
    let game = new_game("Two stores");
    let game_id = game.state.game_id.clone();
    writer.create(game).await.unwrap();
    let before = reader.get(&game_id).await.unwrap().expect("game exists");

    let mut changed = writer.get(&game_id).await.unwrap().unwrap();
    changed.state.action_count += 1;
    assert_eq!(writer.save(&changed).await.unwrap(), WriteOutcome::Written);
    let after = reader.get(&game_id).await.unwrap().expect("game exists");

    assert_eq!(after.version, before.version + 1);
    assert_eq!(after.state.action_count, before.state.action_count + 1);
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_read_sees_a_delete_made_by_another_store() {
    let writer = store().await;
    let reader = store().await;
    let game = new_game("Deleted elsewhere");
    let game_id = game.state.game_id.clone();
    let version = game.version;
    writer.create(game).await.unwrap();
    reader.get(&game_id).await.unwrap().expect("game exists");

    writer.delete(&game_id, version).await.unwrap();

    assert!(reader.get(&game_id).await.unwrap().is_none());
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn an_unreadable_row_is_an_error_and_stays_in_the_table() {
    let game = new_game("Unreadable");
    let game_id = game.state.game_id.clone();
    store().await.create(game).await.unwrap();
    let db = connect().await;
    let unreadable: serde_json::Value = serde_json::from_str(UNREADABLE_STATE).unwrap();
    db.execute(
        "UPDATE games SET state = $2 WHERE game_id = $1",
        &[&game_id, &unreadable],
    )
    .await
    .unwrap();

    let Err(error) = store().await.get(&game_id).await else {
        panic!("an unreadable game must not load");
    };

    assert!(error.downcast_ref::<UnreadableGame>().is_some());
    let row = db
        .query_opt("SELECT state FROM games WHERE game_id = $1", &[&game_id])
        .await
        .unwrap()
        .expect("the row is kept");
    assert_eq!(row.get::<_, serde_json::Value>(0), unreadable);
    remove(&game_id).await;
}

async fn names_matching(store: &GameStore, search: &str) -> Vec<String> {
    let mut names: Vec<String> = store
        .list(None, Some(search), LIST_LIMIT, NO_OFFSET)
        .await
        .unwrap()
        .into_iter()
        .map(|item| item.name)
        .collect();
    names.sort();
    names
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn search_treats_like_wildcards_and_backslash_as_text() {
    let store = store().await;
    let tag = Uuid::new_v4().simple().to_string();
    let names = [
        format!("{tag} 100% sure"),
        format!("{tag} 100x sure"),
        format!("{tag} a_b"),
        format!("{tag} axb"),
        format!(r"{tag} c\d"),
    ];
    let mut game_ids = Vec::new();
    for name in &names {
        let game = new_game(name);
        game_ids.push(game.state.game_id.clone());
        store.create(game).await.unwrap();
    }

    assert_eq!(
        names_matching(&store, &format!("{tag} 100%")).await,
        [names[0].clone()]
    );
    assert_eq!(
        names_matching(&store, &format!("{tag} a_b")).await,
        [names[2].clone()]
    );
    assert_eq!(
        names_matching(&store, &format!(r"{tag} c\d")).await,
        [names[4].clone()]
    );
    assert_eq!(names_matching(&store, &tag).await.len(), names.len());
    for game_id in game_ids {
        remove(&game_id).await;
    }
}
