//! Writes whose COMMIT reached Postgres but whose reply was lost, against a
//! real Postgres. Run them like the tests in `tests_postgres.rs`. Each write
//! must apply once: a second application would advance the version twice.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::deck::format::Format;
use mtg_engine::game::match_state::{
    MatchDeck, MatchLength as StoredMatchLength, MatchSeat, MatchState,
};
use mtg_engine::game::state::{AutoPassMode, GameState, GameStatus, Player};
use mtg_server_sdk::error::SubmitActionError;
use mtg_server_sdk::input::{CreateGameInput, JoinGameInput, LeaveGameInput, SetReadyInput};
use mtg_server_sdk::model::{
    DeckCardCount, DeckCardName, Decklist, DecklistEntry, GameFormat, GameName, MatchLength,
    PlayerName,
};
use mtg_server_sdk::output::CreateGameOutput;
use mtg_server_sdk::server::request::extension::Extension;
use uuid::Uuid;

use super::matches::StoredMatch;
use super::tests_postgres::{connect, db, remove, store};
use super::{GameStore, StoredGame, WriteOutcome};
use crate::bot::{BotDrivers, BotOpponent};
use crate::game_seed::GameSeed;
use crate::handler_helpers::{mutate_game, Commit};
use crate::handlers::{create_game, join_game, leave_game, set_ready};
use crate::player_tokens::PlayerTokens;
use crate::reconnect::Db;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const CREATOR_NAME: &str = "Alice";
const JOINER_NAME: &str = "Bob";
const GAME_NAME: &str = "Lost reply";
const STANDARD: &str = "STANDARD";
pub(super) const BEST_OF_THREE: &str = "BEST_OF_THREE";
const LAND: &str = "Forest";
const LAND_COUNT: i32 = 17;
const TEST_RNG_SEED: u64 = 31;
const ONE_REPLY: usize = 1;
const TWO_REPLIES: usize = 2;

/// A store whose client can be told to lose replies.
pub(super) async fn lossy_store() -> (Db, Arc<GameStore>) {
    store().await;
    let db = db().await;
    let store = GameStore::new(db.clone()).await.expect("create the store");
    (db, store)
}

pub(super) fn seed() -> GameSeed {
    GameSeed::parse(None).expect("an unpinned seed")
}

fn decklist() -> Decklist {
    Decklist::try_from(vec![DecklistEntry {
        card_name: DeckCardName::try_from(LAND.to_string()).unwrap(),
        count: DeckCardCount::try_from(LAND_COUNT).unwrap(),
    }])
    .unwrap()
}

fn create_input(match_length: Option<&str>) -> CreateGameInput {
    CreateGameInput {
        format: GameFormat::try_from(STANDARD).unwrap(),
        game_name: GameName::try_from(GAME_NAME.to_string()).unwrap(),
        player_name: PlayerName::try_from(CREATOR_NAME.to_string()).unwrap(),
        decklist: decklist(),
        sideboard: None,
        time_bank: None,
        match_length: match_length.map(|length| MatchLength::try_from(length).unwrap()),
        bot_opponent: None,
    }
}

pub(super) fn join_input(game_id: &str) -> JoinGameInput {
    JoinGameInput {
        game_id: game_id.to_string(),
        player_name: PlayerName::try_from(JOINER_NAME.to_string()).unwrap(),
        decklist: decklist(),
        sideboard: None,
    }
}

pub(super) async fn create(store: &Arc<GameStore>, match_length: Option<&str>) -> CreateGameOutput {
    create_game(
        create_input(match_length),
        Extension(store.clone()),
        Extension(seed()),
        Extension(BotDrivers::new(BotOpponent::configured(None, None), seed())),
    )
    .await
    .unwrap_or_else(|_| panic!("create the game"))
}

/// The row as a store with an empty cache reads it.
pub(super) async fn stored(game_id: &str) -> Option<StoredGame> {
    store().await.get(game_id).await.expect("read the game")
}

pub(super) async fn stored_match(match_id: &str) -> StoredMatch {
    store()
        .await
        .get_match(match_id)
        .await
        .expect("read the match")
        .expect("the match exists")
}

pub(super) async fn remove_match(match_id: &str) {
    connect()
        .await
        .execute("DELETE FROM matches WHERE match_id = $1", &[&match_id])
        .await
        .expect("delete the test match");
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn create_game_returns_the_game_its_lost_reply_created() {
    let (db, store) = lossy_store().await;
    db.lose_replies(ONE_REPLY);

    let created = create(&store, None).await;

    let game = stored(&created.game_id).await.expect("the game exists");
    assert_eq!(game.version, 0);
    assert_eq!(game.state.players.len(), 1);
    assert!(game.tokens.player_for(&created.player_token).is_some());
    remove(&created.game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn create_game_resends_an_insert_that_never_reached_postgres() {
    let (db, store) = lossy_store().await;
    db.drop_sends(ONE_REPLY);

    let created = create(&store, None).await;

    assert!(stored(&created.game_id).await.is_some());
    remove(&created.game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn join_game_seats_the_player_once_when_the_reply_is_lost() {
    let (db, store) = lossy_store().await;
    let created = create(&store, None).await;
    db.lose_replies(ONE_REPLY);

    let joined = join_game(join_input(&created.game_id), Extension(store.clone()))
        .await
        .unwrap_or_else(|_| panic!("join the game"));

    let game = stored(&created.game_id).await.expect("the game exists");
    assert_eq!(game.version, 1);
    assert_eq!(game.state.players.len(), 2);
    assert_eq!(
        game.tokens.player_for(&joined.player_token),
        Some(&joined.player_id)
    );
    remove(&created.game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn set_ready_applies_once_when_the_reply_is_lost() {
    let (db, store) = lossy_store().await;
    let created = create(&store, None).await;
    db.lose_replies(ONE_REPLY);

    let ready = set_ready(
        SetReadyInput {
            game_id: created.game_id.clone(),
            player_id: created.player_id.clone(),
            player_token: created.player_token.clone(),
            ready: true,
        },
        Extension(store.clone()),
    )
    .await
    .unwrap_or_else(|_| panic!("set ready"));

    assert!(!ready.all_ready);
    let game = stored(&created.game_id).await.expect("the game exists");
    assert_eq!(game.version, 1);
    assert!(game.state.players[0].pregame.ready);
    remove(&created.game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn leave_game_saves_once_when_the_reply_is_lost() {
    let (db, store) = lossy_store().await;
    let created = create(&store, None).await;
    let joined = join_game(join_input(&created.game_id), Extension(store.clone()))
        .await
        .unwrap_or_else(|_| panic!("join the game"));
    db.lose_replies(ONE_REPLY);

    let left = leave_game(
        LeaveGameInput {
            game_id: created.game_id.clone(),
            player_id: joined.player_id.clone(),
            player_token: joined.player_token.clone(),
        },
        Extension(store.clone()),
    )
    .await
    .unwrap_or_else(|_| panic!("leave the game"));

    assert_eq!(left.players_remaining, 1);
    let game = stored(&created.game_id).await.expect("the game exists");
    assert_eq!(game.version, 2);
    assert_eq!(game.state.players.len(), 1);
    remove(&created.game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_last_player_leaving_deletes_the_game_when_the_reply_is_lost() {
    let (db, store) = lossy_store().await;
    let created = create(&store, None).await;
    db.lose_replies(ONE_REPLY);

    let left = leave_game(
        LeaveGameInput {
            game_id: created.game_id.clone(),
            player_id: created.player_id.clone(),
            player_token: created.player_token.clone(),
        },
        Extension(store.clone()),
    )
    .await
    .unwrap_or_else(|_| panic!("leave the game"));

    assert_eq!(left.players_remaining, 0);
    assert!(stored(&created.game_id).await.is_none());
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_submitted_action_applies_and_logs_once_when_the_reply_is_lost() {
    let (db, store) = lossy_store().await;
    let mut state = GameState::new(
        Uuid::new_v4().to_string(),
        GAME_NAME,
        vec![
            Player::new(ALICE, CREATOR_NAME),
            Player::new(BOB, JOINER_NAME),
        ],
        TEST_RNG_SEED,
    );
    state.status = GameStatus::InProgress;
    let game_id = state.game_id.clone();
    store
        .create(StoredGame::new(
            state,
            PlayerTokens::default(),
            Format::Standard,
        ))
        .await
        .unwrap();
    let action = LoggedAction::new(
        ALICE,
        GameAction::SetAutoPass {
            mode: AutoPassMode::default(),
        },
    );
    let changes = AtomicUsize::new(0);
    db.lose_replies(ONE_REPLY);

    mutate_game::<_, SubmitActionError, _>(&store, &game_id, |game| {
        changes.fetch_add(1, Ordering::SeqCst);
        action
            .apply(&mut game.state)
            .expect("the engine accepts it");
        Ok(((), Commit::SaveAction(Box::new(action.clone()))))
    })
    .await
    .unwrap_or_else(|_| panic!("submit the action"));

    assert_eq!(changes.load(Ordering::SeqCst), 1);
    assert_eq!(stored(&game_id).await.expect("the game exists").version, 1);
    let log = store.game_log(&game_id).await.unwrap().expect("the log");
    assert_eq!(log.actions.len(), 1);
    remove(&game_id).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_match_and_its_seats_are_written_once_when_replies_are_lost() {
    let (db, store) = lossy_store().await;
    db.lose_replies(ONE_REPLY);
    let created = create(&store, Some(BEST_OF_THREE)).await;
    let match_id = created.match_id.clone().expect("a match");
    assert_eq!(stored_match(&match_id).await.version, 0);

    db.lose_replies(TWO_REPLIES);
    join_game(join_input(&created.game_id), Extension(store.clone()))
        .await
        .unwrap_or_else(|_| panic!("join the game"));

    let game = stored(&created.game_id).await.expect("the game exists");
    assert_eq!(game.version, 1);
    assert_eq!(game.state.players.len(), 2);
    let seated = stored_match(&match_id).await;
    assert_eq!(seated.version, 1);
    remove(&created.game_id).await;
    remove_match(&match_id).await;
}

fn match_game() -> StoredGame {
    let state = GameState::new(
        Uuid::new_v4().to_string(),
        GAME_NAME,
        vec![Player::new(ALICE, CREATOR_NAME)],
        TEST_RNG_SEED,
    );
    StoredGame::new(state, PlayerTokens::default(), Format::Standard)
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_next_game_of_a_match_is_written_once_when_the_reply_is_lost() {
    let (db, store) = lossy_store().await;
    let first = match_game();
    let created_match = StoredMatch::new(
        MatchState::new(
            Uuid::new_v4().to_string(),
            GAME_NAME,
            StoredMatchLength::BestOfThree,
            MatchSeat::new(ALICE, CREATOR_NAME, MatchDeck::default()),
            first.state.game_id.clone(),
            None,
        ),
        first.tokens.clone(),
        first.format,
    );
    store.create_match(&first, &created_match).await.unwrap();
    let mut advanced = created_match.clone();
    let next = match_game();
    advanced.state.begin_game(next.state.game_id.clone());
    db.lose_replies(ONE_REPLY);

    let outcome = store.save_match_with_game(&advanced, &next).await.unwrap();

    assert_eq!(outcome, WriteOutcome::Written);
    let saved = stored_match(&created_match.state.match_id).await;
    assert_eq!(saved.version, 1);
    assert_eq!(saved.state.games.len(), 2);
    assert!(stored(&next.state.game_id).await.is_some());
    remove(&first.state.game_id).await;
    remove(&next.state.game_id).await;
    remove_match(&created_match.state.match_id).await;
}
