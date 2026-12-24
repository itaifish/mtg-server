//! A kick for a finished game reaches the task that plays it, so the task
//! parks no seat for the game. These tests need no database: they hold the
//! claim the way `BotDrivers::drive` holds it.

use super::seat::BotSeat;
use super::tests_support::{BOT, BOT_SEED};
use super::tests_support_postgres::drivers;

const GAME_ID: &str = "a finished game";

fn seat() -> Option<BotSeat> {
    Some(BotSeat::new(BOT, BOT_SEED))
}

#[tokio::test]
async fn a_task_that_waited_reads_the_finished_game_again() {
    let bots = drivers();
    assert!(bots.claim(GAME_ID));
    let claimed = bots.claimed(GAME_ID);

    bots.drop_finished(GAME_ID);
    let mut seat = seat();
    let claimed = claimed.finish_unless_kicked(&mut seat);

    assert!(claimed.is_some(), "the task ends without a read");
    assert!(seat.is_some(), "the task parked or dropped its seat");
    assert_eq!(bots.parked_seats(), 0);
    assert!(bots.plays(GAME_ID));
    drop(claimed);
    assert!(!bots.plays(GAME_ID));
}

#[tokio::test]
async fn a_task_that_stops_parks_no_seat_for_the_finished_game() {
    let bots = drivers();
    assert!(bots.claim(GAME_ID));
    let claimed = bots.claimed(GAME_ID);

    bots.drop_finished(GAME_ID);
    bots.park(GAME_ID, seat());

    assert_eq!(bots.parked_seats(), 0);
    drop(claimed);
}

#[tokio::test]
async fn a_later_kick_keeps_the_finished_mark() {
    let bots = drivers();
    assert!(bots.claim(GAME_ID));
    let claimed = bots.claimed(GAME_ID);

    bots.drop_finished(GAME_ID);
    assert!(!bots.claim(GAME_ID));
    bots.park(GAME_ID, seat());

    assert_eq!(bots.parked_seats(), 0);
    drop(claimed);
}

#[tokio::test]
async fn a_kick_after_the_task_parked_drops_the_seat() {
    let bots = drivers();
    assert!(bots.claim(GAME_ID));
    let claimed = bots.claimed(GAME_ID);
    let mut seat = seat();
    assert!(claimed.finish_unless_kicked(&mut seat).is_none());
    assert_eq!(bots.parked_seats(), 1);

    bots.drop_finished(GAME_ID);

    assert_eq!(bots.parked_seats(), 0);
}
