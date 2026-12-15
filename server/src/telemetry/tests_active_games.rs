use std::time::{Duration, Instant};

use uuid::Uuid;

use super::active_games::{ActiveGames, ACTIVE_GAME_WINDOW};

const STEP: Duration = Duration::from_secs(1);

#[test]
fn a_game_counts_once_however_often_it_is_touched() {
    let games = ActiveGames::default();
    let game = Uuid::new_v4();
    let now = Instant::now();

    games.touch(game, now);
    games.touch(game, now + STEP);

    assert_eq!(games.count(now + STEP), 1);
}

#[test]
fn a_game_leaves_the_count_once_the_window_passes() {
    let games = ActiveGames::default();
    let start = Instant::now();
    games.touch(Uuid::new_v4(), start);
    games.touch(Uuid::new_v4(), start + ACTIVE_GAME_WINDOW);

    assert_eq!(games.count(start + ACTIVE_GAME_WINDOW), 1);
    assert_eq!(games.count(start + ACTIVE_GAME_WINDOW * 2), 0);
}
