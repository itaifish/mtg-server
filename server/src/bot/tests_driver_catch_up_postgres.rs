//! Two servers take turns playing one game's bot seat. A seat parked on one
//! server reads only the actions that were logged after it, so it follows
//! every state without a read of the whole log. Run these like the tests in
//! `tests_driver_postgres.rs`.

use std::sync::Arc;

use mtg_engine::game::state::GameStatus;

use super::driver::{BotDrivers, BotGame};
use super::follow_trail::FollowTrail;
use super::tests_support_postgres::{
    assert_follows_up_to, bot_actions_logged, create, drivers, kick_after_a_read, store, stored,
    Person,
};
use crate::store::GameStore;

/// More decisions of the person than it takes for the bot to act once.
const MAX_HUMAN_DECISIONS: usize = 500;

/// Has the person decide, with `bots` playing the bot, until `done` holds.
async fn play_until(
    store: &Arc<GameStore>,
    bots: &Arc<BotDrivers>,
    game_id: &str,
    person: &mut Person,
    mut done: impl AsyncFnMut() -> bool,
) {
    for _ in 0..MAX_HUMAN_DECISIONS {
        bots.settled(game_id).await;
        if done().await {
            return;
        }
        let game = stored(store, game_id).await;
        assert_ne!(game.state.status, GameStatus::Finished);
        if !person.decide(store, bots, game_id).await {
            kick_after_a_read(store, bots, &game.state);
        }
    }
    panic!("the game did not get there in {MAX_HUMAN_DECISIONS} decisions of the person");
}

async fn logged_count(store: &GameStore, game_id: &str) -> usize {
    store
        .game_log(game_id)
        .await
        .expect("read the log")
        .map_or(0, |log| log.actions.len())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_parked_seat_catches_up_on_another_servers_actions_without_reading_the_whole_log() {
    let store = store().await;
    let first = drivers();
    let second = drivers();
    let created = create(&store, &first, None)
        .await
        .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();
    let mut person = Person::new(&created.player_id);

    play_until(&store, &first, game_id, &mut person, async || {
        first.parked_trail(game_id).is_some()
    })
    .await;
    let parked: FollowTrail = first.parked_trail(game_id).expect("a parked seat");
    let before = bot_actions_logged(&store, game_id).await;
    play_until(&store, &second, game_id, &mut person, async || {
        bot_actions_logged(&store, game_id).await > before
    })
    .await;
    second.settled(game_id).await;
    // The seat reads the log only for a decision of the bot.
    person.decide_until_the_bot_waits(&store, game_id).await;
    let logged = logged_count(&store, game_id).await;
    let game = stored(&store, game_id).await;
    first.kick(&store, BotGame::of(&game.state).expect("a bot game"));
    first.settled(game_id).await;

    let trail = first
        .parked_trail(game_id)
        .expect("the seat is parked again");
    assert_eq!(trail.reads[..parked.reads.len()], parked.reads[..]);
    assert_eq!(
        trail.reads.get(parked.reads.len()),
        Some(&(logged - parked.followed.len()))
    );
    assert_follows_up_to(&store, game_id, &trail, game.state.action_count).await;
}
