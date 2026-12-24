//! A task's claim on its game ends with the task. These tests need no
//! database: they hold the claim the way `BotDrivers::drive` holds it.

use std::sync::Arc;

use super::tests_support_postgres::drivers;

const GAME_ID: &str = "a game";
const TASK_PANIC: &str = "the task panics";

#[tokio::test]
async fn a_game_that_a_task_plays_starts_no_second_task() {
    let bots = drivers();

    assert!(bots.claim(GAME_ID));
    assert!(!bots.claim(GAME_ID));
    assert!(bots.plays(GAME_ID));
}

#[tokio::test]
async fn a_task_that_panics_frees_its_game() {
    let bots = drivers();
    assert!(bots.claim(GAME_ID));

    let task = tokio::spawn({
        let bots = Arc::clone(&bots);
        async move {
            let _claimed = bots.claimed(GAME_ID);
            panic!("{TASK_PANIC}");
        }
    });
    let ended = task.await;

    assert!(ended.is_err_and(|error| error.is_panic()));
    assert!(!bots.plays(GAME_ID));
    assert!(bots.claim(GAME_ID), "the next kick starts no task");
}

#[tokio::test]
async fn a_task_that_ends_frees_its_game() {
    let bots = drivers();
    assert!(bots.claim(GAME_ID));

    drop(bots.claimed(GAME_ID));

    assert!(!bots.plays(GAME_ID));
}
