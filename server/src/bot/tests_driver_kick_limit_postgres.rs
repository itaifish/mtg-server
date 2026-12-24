//! A server starts no task for one more bot game while it plays as many as
//! it can. Run these like the tests in `tests_driver_postgres.rs`.

use mtg_engine::game::state::{GameState, GameStatus, Player};
use uuid::Uuid;

use super::driver::{BotGame, MAX_BOT_GAMES_PER_TASK};
use super::tests_support::{BOT, GAME_SEED, HUMAN};
use super::tests_support_postgres::{drivers, store};

const GAME_NAME: &str = "Against the bot";
const PERSON_NAME: &str = "Person";
const BOT_NAME: &str = "Bot";

/// A game that waits on the bot, as a handler saw it. The store has no game
/// with this id, so a task that plays it ends at its claim.
fn bot_game(game_id: &str) -> BotGame {
    let mut state = GameState::new(
        game_id,
        GAME_NAME,
        vec![Player::new(HUMAN, PERSON_NAME), Player::bot(BOT, BOT_NAME)],
        GAME_SEED,
    );
    state.status = GameStatus::ChoosingPlayOrder;
    state.play_order_chooser = Some(BOT.to_string());
    BotGame::of(&state).expect("the game waits on the bot")
}

fn new_game_id() -> String {
    Uuid::new_v4().to_string()
}

/// The test runs on one thread, so no task runs between two kicks, and each
/// started task still counts when the next kick comes.
#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_kick_past_the_limit_starts_no_task_until_a_task_ends() {
    let store = store().await;
    let bots = drivers();
    let playing: Vec<String> = (0..MAX_BOT_GAMES_PER_TASK).map(|_| new_game_id()).collect();
    let late = new_game_id();

    for game_id in &playing {
        bots.kick(&store, bot_game(game_id));
    }
    bots.kick(&store, bot_game(&late));

    assert!(playing.iter().all(|game_id| bots.plays(game_id)));
    assert!(!bots.plays(&late));

    for game_id in &playing {
        bots.settled(game_id).await;
    }
    bots.kick(&store, bot_game(&late));

    assert!(bots.plays(&late));
    bots.settled(&late).await;
}
