//! A decision of the bot that panics ends the game with the bot's
//! concession. Run these like the tests in `tests_driver_postgres.rs`.

use std::sync::Arc;

use mtg_engine::game::state::GameStatus;

use super::availability::BotOpponent;
use super::driver::BotDrivers;
use super::seat::bot_player;
use super::tests_support::PanickingPolicy;
use super::tests_support_postgres::{create, kick_after_a_read, seeds, store, stored, Person};

/// More decisions of the person than it takes for the policy to be asked.
const MAX_HUMAN_DECISIONS: usize = 500;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_bot_concedes_a_game_when_its_decision_panics() {
    let store = store().await;
    let bots = BotDrivers::new(BotOpponent::Available(Arc::new(PanickingPolicy)), seeds());
    let created = create(&store, &bots, None)
        .await
        .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();
    bots.settled(game_id).await;

    let mut person = Person::new(&created.player_id);
    let mut decisions = 0;
    let finished = loop {
        let game = stored(&store, game_id).await;
        if game.state.status == GameStatus::Finished {
            break game;
        }
        assert!(
            decisions < MAX_HUMAN_DECISIONS,
            "the policy was never asked"
        );
        decisions += 1;
        if !person.decide(&store, &bots, game_id).await {
            kick_after_a_read(&store, &bots, &game.state);
            bots.settled(game_id).await;
        }
    };

    let bot = bot_player(&finished.state).expect("a bot seat");
    assert!(bot.conceded, "the bot did not concede");
    let person_lost = finished
        .state
        .get_player(&created.player_id)
        .is_some_and(|player| player.has_lost);
    assert!(!person_lost, "the person lost the game");
    let log = store
        .game_log(game_id)
        .await
        .expect("read the log")
        .expect("a started game has a log");
    let last = log.actions.last().expect("the log has an action");
    assert_eq!(last.player_id, bot.id);
    assert!(!bots.plays(game_id));
}
