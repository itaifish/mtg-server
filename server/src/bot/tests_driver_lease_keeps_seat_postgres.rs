//! A server keeps the seat it parked while another server holds the game's
//! lease. Run these like the tests in `tests_driver_postgres.rs`.

use std::time::Duration;

use super::driver::BotGame;
use super::tests_support_postgres::{create, drivers, play_until_parked, store, stored, Person};

const OTHER_TASK: &str = "other-task";
const OTHER_LEASE: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_server_keeps_its_seat_while_another_server_holds_the_lease() {
    let store = store().await;
    let bots = drivers();
    let created = create(&store, &bots, None)
        .await
        .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();
    let mut person = Person::new(&created.player_id);
    play_until_parked(&store, &bots, game_id, &mut person).await;
    let parked = bots.parked_trail(game_id);
    person.decide_until_the_bot_waits(&store, game_id).await;
    assert!(
        store
            .claim_bot_driver(game_id, OTHER_TASK, OTHER_LEASE)
            .await
            .expect("claim the game"),
        "the server kept the lease after it stopped"
    );

    let game = stored(&store, game_id).await;
    bots.kick(
        &store,
        BotGame::of(&game.state).expect("the game waits on the bot"),
    );
    bots.settled(game_id).await;

    assert_eq!(bots.parked_seats(), 1, "the server dropped its seat");
    assert_eq!(bots.parked_trail(game_id), parked);
}
