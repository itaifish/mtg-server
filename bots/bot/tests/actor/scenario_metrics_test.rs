use std::time::Duration;

use mtg_bot::metrics::{names, ActorMetrics};
use mtg_bot::scenario::Kind;

const WINDOW: Duration = Duration::from_secs(10);
const TIMESTAMP_MS: u64 = 1_800_000_000_000;

#[test]
fn scenario_games_are_counted_apart_and_leave_the_timeout_rate_alone() {
    let mut metrics = ActorMetrics::default();
    metrics.game_finished(100, false);
    metrics.game_finished(300, true);
    metrics.scenario_game_finished(Kind::Line, 20);
    metrics.scenario_game_finished(Kind::Recipe, 40);
    metrics.scenario_game_finished(Kind::Recipe, 40);
    assert_eq!(metrics.games(), 5);
    let record = metrics.take(WINDOW, TIMESTAMP_MS);

    assert_eq!(record[names::LINE_SCENARIO_GAMES], 1);
    assert_eq!(record[names::RECIPE_SCENARIO_GAMES], 2);
    assert_eq!(record[names::GAMES_PER_SECOND], 0.5);
    assert_eq!(record[names::DECISIONS_PER_SECOND], 50.0);
    assert_eq!(record[names::TIMEOUT_RATE], 0.5);
}

#[test]
fn an_actor_with_no_scenario_game_reports_zero_of_each_kind() {
    let mut metrics = ActorMetrics::default();
    metrics.game_finished(100, false);
    let record = metrics.take(WINDOW, TIMESTAMP_MS);
    assert_eq!(record[names::LINE_SCENARIO_GAMES], 0);
    assert_eq!(record[names::RECIPE_SCENARIO_GAMES], 0);
    assert_eq!(record[names::GAMES_PER_SECOND], 0.1);
}
