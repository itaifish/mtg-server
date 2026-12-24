//! Reading the action log from a sequence number on, against a real
//! Postgres. Run these like the tests in `tests_postgres.rs`.

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{AutoPassMode, GameState, GameStatus, Player};
use uuid::Uuid;

use super::tests_postgres::{remove, store};
use super::{StoredGame, WriteOutcome};
use crate::player_tokens::PlayerTokens;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const TEST_RNG_SEED: u64 = 23;
const MISSING_GAME: &str = "no-such-game";
const SAVED_ACTIONS: usize = 3;

fn auto_pass(player_id: &str) -> LoggedAction {
    LoggedAction::new(
        player_id,
        GameAction::SetAutoPass {
            mode: AutoPassMode::default(),
        },
    )
}

fn player_ids(actions: &[LoggedAction]) -> Vec<&str> {
    actions
        .iter()
        .map(|action| action.player_id.as_str())
        .collect()
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_read_after_some_actions_returns_only_the_later_ones_in_order() {
    let store = store().await;
    let mut state = GameState::new(
        Uuid::new_v4().to_string(),
        "Log after",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        TEST_RNG_SEED,
    );
    state.status = GameStatus::InProgress;
    let mut game = StoredGame::new(state, PlayerTokens::default(), Format::Standard);
    let game_id = game.state.game_id.clone();
    store.create(game.clone()).await.unwrap();
    let players = [ALICE, BOB, ALICE];
    for player in players {
        let action = auto_pass(player);
        let mut next = game.clone();
        action
            .apply(&mut next.state)
            .expect("the engine accepts it");
        assert_eq!(
            store.save_action(&next, &action).await.unwrap(),
            WriteOutcome::Written
        );
        game = store.get(&game_id).await.unwrap().expect("the game exists");
    }

    let all = store.logged_actions_after(&game_id, 0).await.unwrap();
    let last = store.logged_actions_after(&game_id, 2).await.unwrap();
    let none = store
        .logged_actions_after(&game_id, SAVED_ACTIONS)
        .await
        .unwrap();
    let missing = store.logged_actions_after(MISSING_GAME, 0).await.unwrap();

    assert_eq!(player_ids(&all), players);
    assert_eq!(player_ids(&last), [ALICE]);
    assert!(none.is_empty());
    assert!(missing.is_empty());
    remove(&game_id).await;
}
