//! A write whose reply was lost while another server changed the same row
//! before the read-back, against a real Postgres. Run them like the tests
//! in `tests_postgres.rs`. A trigger stands in for the other server: it
//! gives the row a different write id and a later version in the same
//! statement that saves this write.

use std::sync::atomic::{AtomicUsize, Ordering};

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::deck::format::Format;
use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::{AutoPassMode, GameState, GameStatus, Player};
use mtg_server_sdk::error::SubmitActionError;
use uuid::Uuid;

use super::matches::StoredMatch;
use super::tests_lost_reply::{lossy_store, remove_match};
use super::tests_postgres::{connect, remove};
use super::{StoredGame, Unconfirmed};
use crate::handler_helpers::{mutate_game, Commit};
use crate::player_tokens::PlayerTokens;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const GAME_NAME: &str = "Unconfirmed";
const TEST_RNG_SEED: u64 = 37;
const ONE_REPLY: usize = 1;
const GAMES: Table = Table {
    name: "games",
    key: "game_id",
};
const MATCHES: Table = Table {
    name: "matches",
    key: "match_id",
};

struct Table {
    name: &'static str,
    key: &'static str,
}

/// Makes every write to the row `key` of `table` look as if another server
/// saved the row right after it. Returns the name to pass to
/// `stop_overwriting`.
async fn overwrite_every_write(table: &Table, key: &str) -> String {
    let name = format!("overwrite_{}", Uuid::new_v4().simple());
    let client = connect().await;
    client
        .batch_execute(&format!(
            "CREATE FUNCTION {name}() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN
                 NEW.last_write_id := gen_random_uuid();
                 NEW.version := NEW.version + 1;
                 RETURN NEW;
             END $$;
             CREATE TRIGGER {name} BEFORE INSERT OR UPDATE ON {table} FOR EACH ROW
             WHEN (NEW.{key_column} = '{key}') EXECUTE FUNCTION {name}();",
            table = table.name,
            key_column = table.key,
        ))
        .await
        .expect("install the trigger");
    name
}

async fn stop_overwriting(table: &Table, name: &str) {
    connect()
        .await
        .batch_execute(&format!(
            "DROP TRIGGER {name} ON {table}; DROP FUNCTION {name}();",
            table = table.name
        ))
        .await
        .expect("drop the trigger");
}

fn started_game() -> StoredGame {
    let mut state = GameState::new(
        Uuid::new_v4().to_string(),
        GAME_NAME,
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        TEST_RNG_SEED,
    );
    state.status = GameStatus::InProgress;
    StoredGame::new(state, PlayerTokens::default(), Format::Standard)
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_change_whose_write_cannot_be_confirmed_is_not_rerun() {
    let (db, store) = lossy_store().await;
    let game = started_game();
    let game_id = game.state.game_id.clone();
    store.create(game).await.unwrap();
    let trigger = overwrite_every_write(&GAMES, &game_id).await;
    let action = LoggedAction::new(
        ALICE,
        GameAction::SetAutoPass {
            mode: AutoPassMode::default(),
        },
    );
    let changes = AtomicUsize::new(0);
    db.lose_replies(ONE_REPLY);

    let result = mutate_game::<_, SubmitActionError, _>(&store, &game_id, |game| {
        changes.fetch_add(1, Ordering::SeqCst);
        action
            .apply(&mut game.state)
            .expect("the engine accepts it");
        Ok(((), Commit::SaveAction(Box::new(action.clone()))))
    })
    .await;

    stop_overwriting(&GAMES, &trigger).await;
    assert!(matches!(
        result,
        Err(SubmitActionError::WriteUnconfirmedError(_))
    ));
    assert_eq!(changes.load(Ordering::SeqCst), 1);
    let log = store.game_log(&game_id).await.unwrap().expect("the log");
    assert_eq!(log.actions.len(), 1);
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_create_whose_row_shows_another_write_id_is_unconfirmed() {
    let (db, store) = lossy_store().await;
    let game = started_game();
    let game_id = game.state.game_id.clone();
    let trigger = overwrite_every_write(&GAMES, &game_id).await;
    db.lose_replies(ONE_REPLY);

    let result = store.create(game).await;

    stop_overwriting(&GAMES, &trigger).await;
    let error = result.expect_err("the create cannot be confirmed");
    assert!(error.downcast_ref::<Unconfirmed>().is_some());
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_match_save_whose_row_changed_since_is_unconfirmed() {
    let (db, store) = lossy_store().await;
    let game = started_game();
    let stored = StoredMatch::new(
        MatchState::new(
            Uuid::new_v4().to_string(),
            GAME_NAME,
            MatchLength::BestOfThree,
            MatchSeat::new(ALICE, "Alice", MatchDeck::default()),
            game.state.game_id.clone(),
            None,
        ),
        game.tokens.clone(),
        game.format,
    );
    store.create_match(&game, &stored).await.unwrap();
    let trigger = overwrite_every_write(&MATCHES, &stored.state.match_id).await;
    db.lose_replies(ONE_REPLY);

    let result = store.save_match(&stored).await;

    stop_overwriting(&MATCHES, &trigger).await;
    let error = result.expect_err("the save cannot be confirmed");
    assert!(error.downcast_ref::<Unconfirmed>().is_some());
    remove(&game.state.game_id).await;
    remove_match(&stored.state.match_id).await;
}
