//! Which seat a past checkpoint takes in a scenario game.

use mtg_bot::catalog::Checkpoints;
use mtg_bot::decks::experiment_cells;
use mtg_bot::game::{GameSpec, SeatPlan};
use mtg_bot::players::Player;
use mtg_bot::scenario::draw::ScenarioDraw;
use mtg_bot::scenario::set::{lines, recipes};
use mtg_bot::schedule::{ActorMode, Schedule, PAST_SHARE};

use crate::support::{checkpoint, ACTOR_ID, RUN_ID};

const GAMES: u64 = 2_000;
const NOW_MS: u64 = 1_800_000_000_000;
const NO_SHARE: f64 = 0.0;
const TRAINING_SHARE: f64 = 0.15;
const EVERY_GAME: f64 = 1.0;
const LATEST: u64 = 30;
const PAST: [u64; 2] = [10, 20];

fn schedule(share: f64) -> Schedule {
    let cells = experiment_cells();
    let lines = lines().expect("the line scenarios parse");
    let recipes = recipes().expect("the recipe file parses");
    Schedule {
        run_id: RUN_ID.to_owned(),
        actor_id: ACTOR_ID.to_owned(),
        scenarios: ScenarioDraw::new(share, lines, recipes, &cells)
            .expect("the scenarios fit the cells"),
        cells,
        mode: ActorMode::SelfPlay {
            past_share: PAST_SHARE,
        },
    }
}

fn games(share: f64) -> Vec<GameSpec> {
    let checkpoints = Checkpoints {
        latest: Some(checkpoint(LATEST)),
        past: PAST.map(checkpoint).to_vec(),
    };
    let schedule = schedule(share);
    (0..GAMES)
        .map(|game| schedule.game(game, &checkpoints, NOW_MS).expect("a game"))
        .collect()
}

fn latest() -> SeatPlan {
    SeatPlan {
        player: Player::Checkpoint(checkpoint(LATEST)),
        record: true,
    }
}

fn plays_past(spec: &GameSpec) -> bool {
    spec.seats.iter().any(|seat| *seat != latest())
}

#[test]
fn a_past_checkpoint_never_takes_the_storm_seat_of_a_scenario_game() {
    let plain = games(NO_SHARE);
    let scripted = games(EVERY_GAME);
    let mut against_past = 0;
    let mut moved = 0;
    for (before, after) in plain.iter().zip(&scripted) {
        let start = after.scenario.as_ref().expect("every game is a scenario");
        let storm = start.scenario.storm_seat;
        let Some(past) = before.seats.iter().find(|seat| **seat != latest()) else {
            assert_eq!(after.seats, before.seats);
            continue;
        };
        against_past += 1;
        assert!(!past.record);
        assert_eq!(after.seats[storm.index()], latest());
        assert_eq!(after.seats[storm.opponent().index()], *past);
        moved += usize::from(after.seats != before.seats);
    }
    assert!(against_past > 0);
    assert!(
        moved > 0,
        "some past checkpoint was drawn into the Storm seat"
    );
    assert!(moved < against_past);
}

#[test]
fn a_game_with_no_scenario_keeps_its_seats() {
    let plain = games(NO_SHARE);
    let mixed = games(TRAINING_SHARE);
    let mut against_past = 0;
    for (before, after) in plain.iter().zip(&mixed) {
        if after.scenario.is_none() {
            assert_eq!(after.seats, before.seats);
            against_past += usize::from(plays_past(after));
        }
    }
    assert!(against_past > 0);
}
