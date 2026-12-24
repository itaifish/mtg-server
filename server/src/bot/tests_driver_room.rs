//! The games a task plays and the games whose seat is parked share one
//! limit. These tests need no database.

use std::sync::Arc;

use super::driver::{BotDrivers, MAX_BOT_GAMES_PER_TASK};
use super::seat::BotSeat;
use super::tests_support::{BOT, BOT_SEED};
use super::tests_support_postgres::drivers;

const RUNNING_GAMES: usize = MAX_BOT_GAMES_PER_TASK / 2;
const PARKED_GAMES: usize = MAX_BOT_GAMES_PER_TASK - RUNNING_GAMES;
const NEW_GAME: &str = "a new game";

fn running_game(index: usize) -> String {
    format!("running {index}")
}

fn parked_game(index: usize) -> String {
    format!("parked {index}")
}

fn seat() -> Option<BotSeat> {
    Some(BotSeat::new(BOT, BOT_SEED))
}

/// A server that plays `RUNNING_GAMES` and parks the seats of
/// `PARKED_GAMES` other games, which fills its limit.
fn full_server() -> Arc<BotDrivers> {
    let bots = drivers();
    for index in 0..PARKED_GAMES {
        bots.park(&parked_game(index), seat());
    }
    for index in 0..RUNNING_GAMES {
        assert!(bots.claim(&running_game(index)), "the limit has room");
    }
    assert_eq!(bots.parked_seats(), PARKED_GAMES);
    assert!(!bots.has_room_for_a_game());
    bots
}

#[tokio::test]
async fn a_full_server_starts_no_task_for_a_new_game() {
    let bots = full_server();

    assert!(!bots.claim(NEW_GAME));
    assert!(!bots.plays(NEW_GAME));
}

#[tokio::test]
async fn a_full_server_parks_no_seat_of_a_new_game() {
    let bots = full_server();

    bots.park(NEW_GAME, seat());

    assert_eq!(bots.parked_seats(), PARKED_GAMES);
}

#[tokio::test]
async fn a_full_server_starts_a_task_for_a_game_whose_seat_it_parked() {
    let bots = full_server();
    let game_id = parked_game(0);

    assert!(bots.claim(&game_id));
    assert!(bots.plays(&game_id));
}

#[tokio::test]
async fn a_full_server_parks_the_seat_of_a_game_it_counts() {
    let bots = full_server();

    bots.park(&parked_game(0), seat());
    assert_eq!(bots.parked_seats(), PARKED_GAMES);

    bots.park(&running_game(0), seat());
    assert_eq!(bots.parked_seats(), PARKED_GAMES + 1);
}
