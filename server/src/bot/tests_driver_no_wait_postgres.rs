//! The bot's task starts only for a game that waits on the bot, and a task
//! that finds its game waiting on the person reads no log. Run these like
//! the tests in `tests_driver_postgres.rs`.

use mtg_engine::game::state::GameState;

use super::driver::BotGame;
use super::seat::{bot_player, waits_on};
use super::tests_support_postgres::{
    create, drivers, play_until_parked, store, stored, Person, MAX_HUMAN_DECISIONS,
};

fn waits_on_the_bot(state: &GameState) -> bool {
    let bot = bot_player(state).expect("the game has a bot seat");
    waits_on(state, &bot.id)
}

/// The test runs on one thread, so a task that a save started has not run
/// when the save returns, and it still counts as playing the game.
#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn only_an_action_that_hands_the_game_to_the_bot_starts_a_task() {
    let store = store().await;
    let bots = drivers();
    let created = create(&store, &bots, None)
        .await
        .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();
    let mut person = Person::new(&created.player_id);
    let mut kept_by_the_person = 0;
    let mut handed_to_the_bot = 0;

    for _ in 0..MAX_HUMAN_DECISIONS {
        if kept_by_the_person > 0 && handed_to_the_bot > 0 {
            return;
        }
        bots.settled(game_id).await;
        let actions = person
            .next_actions(&store, game_id)
            .await
            .expect("the game waits on the person");
        for action in actions {
            let saved = person.save(&store, &bots, game_id, action).await;
            let started = bots.plays(game_id);
            bots.settled(game_id).await;
            let game = stored(&store, game_id).await;
            if started {
                assert!(
                    game.state.action_count > saved,
                    "a task started and the bot took no action"
                );
                handed_to_the_bot += 1;
            } else {
                assert!(
                    !waits_on_the_bot(&game.state),
                    "the game waits on the bot and no task plays it"
                );
                assert_eq!(game.state.action_count, saved);
                kept_by_the_person += 1;
            }
        }
        person.accepted();
    }
    panic!(
        "{kept_by_the_person} actions left the game with the person and {handed_to_the_bot} \
         handed it to the bot in {MAX_HUMAN_DECISIONS} decisions of the person"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_task_that_finds_the_game_waiting_on_the_person_reads_no_log() {
    let store = store().await;
    let creator = drivers();
    let created = create(&store, &creator, None)
        .await
        .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();
    let mut person = Person::new(&created.player_id);
    play_until_parked(&store, &creator, game_id, &mut person).await;
    person.decide_until_the_bot_waits(&store, game_id).await;
    let read = stored(&store, game_id).await;
    let kick = || BotGame::of(&read.state).expect("the game waits on the bot");
    creator.kick(&store, kick());
    creator.settled(game_id).await;
    let game = stored(&store, game_id).await;
    assert!(!waits_on_the_bot(&game.state));
    let parked = creator.parked_trail(game_id);

    // Each kick below comes from a read older than the bot's decision. A new
    // seat would read the whole log, and its task would park it.
    let reader = drivers();
    reader.kick(&store, kick());
    reader.settled(game_id).await;
    creator.kick(&store, kick());
    creator.settled(game_id).await;

    assert_eq!(reader.parked_seats(), 0, "the new seat read the log");
    assert_eq!(creator.parked_trail(game_id), parked);
}
