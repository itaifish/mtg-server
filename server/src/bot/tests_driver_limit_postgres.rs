//! A server refuses a new bot game while it plays as many as it can. Run
//! these like the tests in `tests_driver_postgres.rs`.

use mtg_server_sdk::error::CreateGameError;

use super::driver::MAX_BOT_GAMES_PER_TASK;
use super::tests_support_postgres::{create, drivers, play_until_parked, store, Person};
use crate::handlers::NO_ROOM_FOR_A_BOT_GAME_MESSAGE;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_server_refuses_a_bot_game_past_its_limit() {
    let store = store().await;
    let bots = drivers();
    for _ in 0..MAX_BOT_GAMES_PER_TASK {
        let created = create(&store, &bots, None)
            .await
            .unwrap_or_else(|_| panic!("a game under the limit is created"));
        // A game counts while this server parks its seat.
        let mut person = Person::new(&created.player_id);
        play_until_parked(&store, &bots, &created.game_id, &mut person).await;
    }

    let refused = create(&store, &bots, None).await;

    let Err(CreateGameError::ValidationException(refusal)) = refused else {
        panic!("a game past the limit was not refused as invalid input");
    };
    assert_eq!(refusal.message, NO_ROOM_FOR_A_BOT_GAME_MESSAGE);
}
