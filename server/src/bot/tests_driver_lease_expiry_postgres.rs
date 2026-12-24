//! A task whose lease ran out while its decision waited, and whose game
//! another server played in the meantime. Run these like the tests in
//! `tests_driver_postgres.rs`.

use std::sync::Arc;

use mtg_server_sdk::server::request::extension::Extension;

use super::availability::BotOpponent;
use super::driver::{BotDrivers, BotGame};
use super::policy::SeatPolicy;
use super::tests_driver_lease_postgres::{play_until_the_policy_is_asked, HeldPolicy};
use super::tests_support_postgres::{
    assert_follows_up_to, bot_actions_logged, create_input, drivers, kick_after_a_read, seeds,
    store, stored, Person,
};
use crate::handlers::create_game;
use crate::store::tests_postgres_bot_driver::expire_lease;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_task_whose_lease_ran_out_catches_up_on_another_servers_decisions() {
    let store = store().await;
    let held = Arc::new(HeldPolicy::default());
    let held_policy: Arc<dyn SeatPolicy> = Arc::clone(&held) as Arc<dyn SeatPolicy>;
    let first = BotDrivers::new(BotOpponent::Available(held_policy), seeds());
    let second = drivers();
    let created = create_game(
        create_input(None),
        Extension(Arc::clone(&store)),
        Extension(seeds()),
        Extension(Arc::clone(&first)),
    )
    .await
    .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();
    play_until_the_policy_is_asked(&store, &first, &held, game_id, &created.player_id).await;
    let before = bot_actions_logged(&store, game_id).await;

    expire_lease(game_id).await;
    let held_game = stored(&store, game_id).await;
    kick_after_a_read(&store, &second, &held_game.state);
    second.settled(game_id).await;
    let after = bot_actions_logged(&store, game_id).await;
    assert!(after > before, "the second server did not play the bot");
    held.open();
    first.settled(game_id).await;
    // The seat reads the log only for a decision of the bot.
    Person::new(&created.player_id)
        .decide_until_the_bot_waits(&store, game_id)
        .await;
    let game = stored(&store, game_id).await;
    first.kick(&store, BotGame::of(&game.state).expect("a bot game"));
    first.settled(game_id).await;

    let trail = first
        .parked_trail(game_id)
        .expect("the first server parked a seat that follows the game");
    assert_follows_up_to(&store, game_id, &trail, game.state.action_count).await;
}
