//! Runs `replay-check` against games seeded in a real Postgres. Run these
//! like the tests in `store/tests_postgres.rs`. Each test seeds a separate
//! schema, so the games it damages stay out of the store test that replays
//! every game in the database.

use std::env;
use std::sync::Arc;
use std::time::Duration;

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{AutoPassMode, GameState, GameStatus, Player};
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

use super::args::{
    Database, ALL_FLAG, DATABASE_URL_FLAG, GAME_ID_FLAG, LIMIT_FLAG, REPLAY_CHECK, SINCE_FLAG,
};
use super::source::Source;
use super::tests_run::{ran, Ran};
use super::{EXIT_ERROR, EXIT_MATCH, EXIT_MISMATCH};
use crate::player_tokens::PlayerTokens;
use crate::reconnect::Db;
use crate::store::{GameStore, StoredGame, WriteOutcome};

const DATABASE_URL_ENV_VAR: &str = "MTG_TEST_DATABASE_URL";
const SCHEMA_PREFIX: &str = "replay_check_";
const URI_SCHEMES: [&str; 2] = ["postgres://", "postgresql://"];
const ALICE: &str = "alice";
const BOB: &str = "bob";
const TEST_RNG_SEED: u64 = 23;
const CHANGED_TURN: i32 = 99;
const FIRST_SEQUENCE: i64 = 0;
pub(super) const LONG_AGO: &str = "2000-01-01";
const FAR_AHEAD: &str = "2999-01-01T00:00:00Z";
const NOT_A_DATE: &str = "yesterday-ish";
const UNKNOWN_GAME: &str = "no-such-game";
const SHORT_TIMEOUT: Duration = Duration::from_millis(200);
const SLOW_STATEMENT: &str = "SELECT pg_sleep(5)";

/// `url` with the schema as the only one on the search path.
fn in_schema(url: &str, schema: &str) -> String {
    if URI_SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
        let separator = if url.contains('?') { '&' } else { '?' };
        format!("{url}{separator}options=-c%20search_path%3D{schema}")
    } else {
        format!("{url} options='-c search_path={schema}'")
    }
}

async fn client(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls)
        .await
        .expect("connect to the test database");
    tokio::spawn(connection);
    client
}

/// A schema with the tables of the server and nothing in them.
pub(super) struct Seeded {
    schema: String,
    url: String,
    client: Client,
    store: Arc<GameStore>,
}

impl Seeded {
    pub(super) async fn new() -> Self {
        let base = env::var(DATABASE_URL_ENV_VAR)
            .unwrap_or_else(|_| panic!("{DATABASE_URL_ENV_VAR} must be set"));
        let schema = format!("{SCHEMA_PREFIX}{}", Uuid::new_v4().simple());
        client(&base)
            .await
            .batch_execute(&format!("CREATE SCHEMA {schema}"))
            .await
            .expect("create the schema");
        let url = in_schema(&base, &schema);
        let db = Db::connect_url(&url)
            .await
            .expect("connect to the test database");
        Self {
            client: client(&url).await,
            store: GameStore::new(db).await.expect("create the tables"),
            schema,
            url,
        }
    }

    async fn create(&self, status: GameStatus) -> StoredGame {
        let mut state = GameState::new(
            Uuid::new_v4().to_string(),
            "Replay check",
            vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
            TEST_RNG_SEED,
        );
        state.status = status;
        let game = StoredGame::new(state, PlayerTokens::default(), Format::Standard);
        self.store.create(game.clone()).await.expect("create");
        game
    }

    pub(super) async fn lobby(&self) -> String {
        self.create(GameStatus::WaitingForPlayers)
            .await
            .state
            .game_id
    }

    /// A game the server played to the end through two logged actions.
    pub(super) async fn played_game(&self) -> String {
        let mut game = self.create(GameStatus::InProgress).await;
        let actions = [
            LoggedAction::new(
                ALICE,
                GameAction::SetAutoPass {
                    mode: AutoPassMode::default(),
                },
            ),
            LoggedAction::new(BOB, GameAction::Concede),
        ];
        for action in &actions {
            action
                .apply(&mut game.state)
                .expect("the engine accepts it");
            let outcome = self.store.save_action(&game, action).await.expect("save");
            assert_eq!(outcome, WriteOutcome::Written);
            game.version += 1;
        }
        game.state.game_id
    }

    pub(super) async fn change_stored_turn(&self, game_id: &str) {
        self.client
            .execute(
                "UPDATE games SET state = jsonb_set(state, '{turn_number}', to_jsonb($2::int))
                 WHERE game_id = $1",
                &[&game_id, &CHANGED_TURN],
            )
            .await
            .expect("change the stored state");
    }

    /// Makes the row look as a save by `build` leaves it. `None` is a row
    /// last saved before the column existed.
    pub(super) async fn set_saved_by(&self, game_id: &str, build: Option<&str>) {
        self.client
            .execute(
                "UPDATE games SET saved_by = $2 WHERE game_id = $1",
                &[&game_id, &build],
            )
            .await
            .expect("change the build that saved the row");
    }

    /// Makes the row look as the save that started the game by `build`
    /// leaves it. `None` is a game that started before the column existed.
    pub(super) async fn set_started_by(&self, game_id: &str, build: Option<&str>) {
        self.client
            .execute(
                "UPDATE games SET started_by = $2 WHERE game_id = $1",
                &[&game_id, &build],
            )
            .await
            .expect("change the build that started the game");
    }

    async fn lose_first_action(&self, game_id: &str) {
        self.client
            .execute(
                "DELETE FROM game_actions WHERE game_id = $1 AND sequence = $2",
                &[&game_id, &FIRST_SEQUENCE],
            )
            .await
            .expect("delete the action");
    }

    pub(super) async fn replay_check(&self, words: &[&str]) -> Ran {
        let mut all = vec![REPLAY_CHECK, DATABASE_URL_FLAG, &self.url];
        all.extend_from_slice(words);
        ran(&all).await
    }

    async fn stored_games(&self) -> i64 {
        self.client
            .query_one("SELECT COUNT(*) FROM games", &[])
            .await
            .expect("count the games")
            .get(0)
    }

    pub(super) async fn drop(self) {
        self.client
            .batch_execute(&format!("DROP SCHEMA {} CASCADE", self.schema))
            .await
            .expect("drop the schema");
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn seeded_games_that_replay_to_their_state_pass() {
    let seeded = Seeded::new().await;
    seeded.played_game().await;
    seeded.played_game().await;
    seeded.lobby().await;

    let ran = seeded.replay_check(&[ALL_FLAG]).await;

    assert_eq!(ran.exit_code, EXIT_MATCH, "{}", ran.err);
    assert_eq!(ran.out, "games checked: 2, matching: 2, mismatches: 0\n");
    assert!(ran.err.is_empty(), "{}", ran.err);
    seeded.drop().await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_changed_state_and_a_lost_action_are_reported_by_game() {
    let seeded = Seeded::new().await;
    let intact = seeded.played_game().await;
    let changed = seeded.played_game().await;
    let short = seeded.played_game().await;
    seeded.change_stored_turn(&changed).await;
    seeded.lose_first_action(&short).await;

    let all = seeded.replay_check(&[ALL_FLAG]).await;

    assert_eq!(all.exit_code, EXIT_MISMATCH, "{}", all.err);
    let lines: Vec<&str> = all.out.lines().collect();
    assert_eq!(lines.len(), 3, "{}", all.out);
    let changed_line = format!(
        "MISMATCH {changed}: the replay and the stored state first differ at turn_number: \
         replayed 0, stored {CHANGED_TURN}"
    );
    assert!(lines.contains(&changed_line.as_str()), "{}", all.out);
    let short_line =
        format!("MISMATCH {short}: actions in the log: 1, actions the game row counts: 2");
    assert!(lines.contains(&short_line.as_str()), "{}", all.out);
    assert_eq!(lines[2], "games checked: 3, matching: 1, mismatches: 2");

    let one_intact = seeded.replay_check(&[GAME_ID_FLAG, &intact]).await;
    assert_eq!(one_intact.exit_code, EXIT_MATCH, "{}", one_intact.err);
    assert_eq!(
        one_intact.out,
        "games checked: 1, matching: 1, mismatches: 0\n"
    );
    let one_changed = seeded.replay_check(&[GAME_ID_FLAG, &changed]).await;
    assert_eq!(one_changed.exit_code, EXIT_MISMATCH, "{}", one_changed.err);
    assert!(
        one_changed.out.starts_with(&changed_line),
        "{}",
        one_changed.out
    );
    seeded.drop().await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_limit_and_the_date_narrow_a_full_run() {
    let seeded = Seeded::new().await;
    let older = seeded.played_game().await;
    seeded.played_game().await;
    seeded.change_stored_turn(&older).await;

    let limited = seeded.replay_check(&[ALL_FLAG, LIMIT_FLAG, "1"]).await;
    let since_long_ago = seeded.replay_check(&[ALL_FLAG, SINCE_FLAG, LONG_AGO]).await;
    let since_far_ahead = seeded
        .replay_check(&[ALL_FLAG, SINCE_FLAG, FAR_AHEAD])
        .await;
    let not_a_date = seeded
        .replay_check(&[ALL_FLAG, SINCE_FLAG, NOT_A_DATE])
        .await;

    // The newest save comes first, so the limit leaves out the changed game.
    assert_eq!(limited.exit_code, EXIT_MATCH, "{}", limited.err);
    assert_eq!(
        limited.out,
        "games checked: 1, matching: 1, mismatches: 0\n\
         started games not checked: 1 (raise --limit to check them)\n"
    );
    assert_eq!(since_long_ago.exit_code, EXIT_MISMATCH);
    assert!(
        since_long_ago
            .out
            .ends_with("games checked: 2, matching: 1, mismatches: 1\n"),
        "{}",
        since_long_ago.out
    );
    assert_eq!(since_far_ahead.exit_code, EXIT_MATCH);
    assert_eq!(
        since_far_ahead.out,
        "games checked: 0, matching: 0, mismatches: 0\n"
    );
    assert_eq!(not_a_date.exit_code, EXIT_ERROR);
    assert!(
        not_a_date
            .err
            .starts_with("error: could not list the started games"),
        "{}",
        not_a_date.err
    );
    assert!(not_a_date.out.is_empty(), "{}", not_a_date.out);
    seeded.drop().await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_lobby_or_an_unknown_game_is_an_error() {
    let seeded = Seeded::new().await;
    let lobby = seeded.lobby().await;

    let not_started = seeded.replay_check(&[GAME_ID_FLAG, &lobby]).await;
    let unknown = seeded.replay_check(&[GAME_ID_FLAG, UNKNOWN_GAME]).await;

    assert_eq!(not_started.exit_code, EXIT_ERROR);
    assert_eq!(
        not_started.err,
        format!("error: game {lobby} has not started, so it has no log\n")
    );
    assert_eq!(unknown.exit_code, EXIT_ERROR);
    assert_eq!(
        unknown.err,
        format!("error: game {UNKNOWN_GAME} does not exist\n")
    );
    seeded.drop().await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_session_refuses_writes_and_cancels_a_slow_statement() {
    let seeded = Seeded::new().await;
    seeded.played_game().await;
    let database = Database::Url {
        url: seeded.url.clone(),
        tls: false,
    };
    let source = Source::connect(&database, SHORT_TIMEOUT)
        .await
        .expect("connect");

    for write in [
        "DELETE FROM games",
        "UPDATE games SET name = 'changed'",
        "CREATE TABLE scratch (id INT)",
    ] {
        let error = source
            .client()
            .execute(write, &[])
            .await
            .expect_err("the session is read-only");
        assert_eq!(
            error.code(),
            Some(&SqlState::READ_ONLY_SQL_TRANSACTION),
            "{write}: {error}"
        );
    }
    let slow = source
        .client()
        .execute(SLOW_STATEMENT, &[])
        .await
        .expect_err("the statement runs past the timeout");
    assert_eq!(slow.code(), Some(&SqlState::QUERY_CANCELED), "{slow}");

    assert_eq!(seeded.stored_games().await, 1);
    seeded.drop().await;
}
