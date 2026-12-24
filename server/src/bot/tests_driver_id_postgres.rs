//! A server holds every lease under one name, so a task that retries after
//! a claim whose reply was lost renews that claim. Run these like the tests
//! in `tests_driver_postgres.rs`.

use std::time::Duration;

use super::tests_support_postgres::{
    bot_actions_logged, create, drivers, kick_after_a_read, store, stored, Person,
};

/// Longer than the test takes, so only a renewal lets the bot play.
const LANDED_LEASE: Duration = Duration::from_secs(600);
/// More decisions of the person than it takes for the bot to act once.
const MAX_HUMAN_DECISIONS: usize = 500;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_server_plays_a_game_whose_lease_a_lost_claim_of_its_took() {
    let store = store().await;
    let bots = drivers();
    let created = create(&store, &bots, None)
        .await
        .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();
    bots.settled(game_id).await;
    let before = bot_actions_logged(&store, game_id).await;

    assert!(store
        .claim_bot_driver(game_id, bots.driver(), LANDED_LEASE)
        .await
        .expect("claim the game"));
    let mut person = Person::new(&created.player_id);
    let mut decisions = 0;
    while bot_actions_logged(&store, game_id).await == before {
        assert!(decisions < MAX_HUMAN_DECISIONS, "the bot never played");
        decisions += 1;
        if !person.decide(&store, &bots, game_id).await {
            let game = stored(&store, game_id).await;
            kick_after_a_read(&store, &bots, &game.state);
            bots.settled(game_id).await;
        }
    }

    assert_ne!(drivers().driver(), bots.driver());
}
