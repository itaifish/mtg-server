//! Which games of a self-play actor start from a scenario, and how the
//! scenario, the seat, the opening and the takeover are drawn.

use std::collections::{BTreeMap, BTreeSet};

use mtg_bot::catalog::Checkpoints;
use mtg_bot::decks::experiment_cells;
use mtg_bot::game::{GameSpec, ScenarioStart};
use mtg_bot::players::Player;
use mtg_bot::scenario::draw::{DrawError, ScenarioDraw, RECIPE_SHARE};
use mtg_bot::scenario::set::{lines, recipes};
use mtg_bot::scenario::Kind;
use mtg_bot::schedule::{ActorMode, Schedule, PAST_SHARE};
use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::soak::{Deck, Matchup};
use mtg_env::POLICY_STREAM;

use crate::support::{checkpoint, ACTOR_ID, RUN_ID};

const GAMES: u64 = 2_000;
const NOW_MS: u64 = 1_800_000_000_000;
const TRAINING_SHARE: f64 = 0.15;
/// Four standard errors of a 15% share over 2,000 games is 3.2 points.
const SHARE_SLACK: f64 = 0.032;
/// Four standard errors of an 80% share over 2,000 games is 3.6 points.
const RECIPE_SLACK: f64 = 0.036;
/// Four standard errors of a 50% share over the 1,600 recipe games is 5
/// points.
const HALF_SLACK: f64 = 0.05;
const SELF_PLAY: ActorMode = ActorMode::SelfPlay {
    past_share: PAST_SHARE,
};
const GORYOS_MIRROR: Matchup = Matchup {
    first: Deck::EsperGoryos,
    second: Deck::EsperGoryos,
};

fn draw(share: f64, cells: &[Matchup]) -> Result<ScenarioDraw, DrawError> {
    let lines = lines().expect("the line scenarios parse");
    let recipes = recipes().expect("the recipe file parses");
    ScenarioDraw::new(share, lines, recipes, cells)
}

fn schedule(mode: ActorMode, share: f64) -> Schedule {
    let cells = experiment_cells();
    Schedule {
        run_id: RUN_ID.to_owned(),
        actor_id: ACTOR_ID.to_owned(),
        scenarios: draw(share, &cells).expect("the scenarios fit the cells"),
        cells,
        mode,
    }
}

fn pool() -> Checkpoints {
    Checkpoints {
        latest: Some(checkpoint(30)),
        past: vec![checkpoint(10), checkpoint(20)],
    }
}

fn games(schedule: &Schedule) -> Vec<GameSpec> {
    (0..GAMES)
        .map(|game| schedule.game(game, &pool(), NOW_MS).expect("a game"))
        .collect()
}

fn scripted(specs: &[GameSpec]) -> Vec<(&GameSpec, &ScenarioStart)> {
    specs
        .iter()
        .filter_map(|spec| spec.scenario.as_ref().map(|start| (spec, start)))
        .collect()
}

fn share_of(count: usize, total: usize) -> f64 {
    count as f64 / total as f64
}

#[test]
fn no_share_leaves_every_game_as_it_was() {
    let with_scenarios = schedule(SELF_PLAY, 0.0);
    let without = Schedule {
        scenarios: ScenarioDraw::default(),
        ..with_scenarios.clone()
    };
    assert_eq!(games(&with_scenarios), games(&without));
    assert!(scripted(&games(&with_scenarios)).is_empty());
}

#[test]
fn the_share_of_scenario_games_is_the_one_asked_for() {
    let specs = games(&schedule(SELF_PLAY, TRAINING_SHARE));
    let share = share_of(scripted(&specs).len(), specs.len());
    assert!((share - TRAINING_SHARE).abs() < SHARE_SLACK, "{share}");
}

#[test]
fn a_scenario_schedule_repeats_from_its_ids() {
    let schedule = schedule(SELF_PLAY, 1.0);
    assert_eq!(games(&schedule), games(&schedule));
}

#[test]
fn a_game_that_is_not_a_scenario_keeps_its_seed_and_cell() {
    let plain = games(&schedule(SELF_PLAY, 0.0));
    let mixed = games(&schedule(SELF_PLAY, TRAINING_SHARE));
    for (before, after) in plain.iter().zip(&mixed) {
        if after.scenario.is_none() {
            assert_eq!(before, after);
        }
        assert_eq!(before.episode_id, after.episode_id);
    }
}

#[test]
fn the_recipe_share_of_the_scenario_games_are_recipes() {
    let specs = games(&schedule(SELF_PLAY, 1.0));
    let starts = scripted(&specs);
    assert_eq!(starts.len(), specs.len());
    let recipes = starts
        .iter()
        .filter(|(_, start)| start.scenario.kind() == Kind::Recipe)
        .count();
    let share = share_of(recipes, starts.len());
    assert!((share - RECIPE_SHARE).abs() < RECIPE_SLACK, "{share}");
}

#[test]
fn a_line_game_plays_the_deal_of_its_scenario_with_a_separate_policy_stream() {
    let plain = games(&schedule(SELF_PLAY, 0.0));
    let specs = games(&schedule(SELF_PLAY, 1.0));
    let mut names = BTreeSet::new();
    let mut policy_seeds = BTreeSet::new();
    let mut seats = BTreeSet::new();
    for (index, (spec, start)) in scripted(&specs).into_iter().enumerate() {
        let scenario = &start.scenario;
        assert_eq!(start.policy_seed, plain[index].game_seed ^ POLICY_STREAM);
        if scenario.kind() != Kind::Line {
            continue;
        }
        assert_eq!(Some(spec.game_seed), scenario.fixed_seed());
        assert_eq!(spec.matchup, scenario.matchup);
        assert!(scenario.takeovers().contains(&start.takeover));
        assert!(start.takeover < scenario.steps.len());
        names.insert(scenario.name.clone());
        policy_seeds.insert(start.policy_seed);
        seats.insert(scenario.storm_seat.name());
    }
    let all = lines().expect("the line scenarios parse");
    assert_eq!(names.len(), all.len(), "every line scenario is drawn");
    assert!(policy_seeds.len() > names.len());
    assert_eq!(seats.len(), Seat::ALL.len());
}

#[test]
fn a_recipe_game_deals_from_the_seed_of_its_game_in_every_seat_and_opening() {
    let plain = games(&schedule(SELF_PLAY, 0.0));
    let specs = games(&schedule(SELF_PLAY, 1.0));
    let mut variants: BTreeMap<(String, String, &str, &str), usize> = BTreeMap::new();
    let mut drawn = BTreeMap::new();
    for (index, (spec, start)) in scripted(&specs).into_iter().enumerate() {
        let scenario = &start.scenario;
        if scenario.kind() != Kind::Recipe {
            continue;
        }
        assert_eq!(spec.game_seed, plain[index].game_seed);
        assert_eq!(spec.matchup, scenario.matchup);
        assert!(scenario.takeovers().contains(&start.takeover));
        let opening = scenario.opponent_opening.clone().expect("an opening");
        let opponent = match scenario.storm_seat {
            Seat::Play => scenario.matchup.second,
            Seat::Draw => scenario.matchup.first,
        };
        let key = (
            scenario.name.clone(),
            opening,
            scenario.storm_seat.name(),
            opponent.preset_id(),
        );
        *variants.entry(key).or_default() += 1;
        *drawn.entry(scenario.name.clone()).or_insert(0_usize) += 1;
    }
    let file = recipes().expect("the recipe file parses");
    assert_eq!(drawn.len(), file.recipes.len(), "every recipe is drawn");
    let total: usize = drawn.values().sum();
    for (name, count) in &drawn {
        let share = share_of(*count, total);
        let even = 1.0 / file.recipes.len() as f64;
        assert!((share - even).abs() < HALF_SLACK, "{name}: {share}");
    }
    let mut fitting = 0;
    for recipe in &file.recipes {
        for seat in Seat::ALL {
            for opponent in [Deck::RubyStorm, Deck::EsperGoryos] {
                for opening in file.openings_for(opponent, seat.opponent()) {
                    let variant = (
                        recipe.name.clone(),
                        opening.name.clone(),
                        seat.name(),
                        opponent.preset_id(),
                    );
                    assert!(variants.contains_key(&variant), "{variant:?} is drawn");
                    fitting += 1;
                }
            }
        }
    }
    assert_eq!(variants.len(), fitting, "{variants:?}");
}

#[test]
fn only_self_play_starts_from_a_scenario() {
    let probe = ActorMode::Probe {
        deck: Deck::RubyStorm,
        opponent: Player::Checkpoint(checkpoint(10)),
    };
    for mode in [ActorMode::BehaviorCloning, probe] {
        let specs = games(&schedule(mode, 1.0));
        assert!(scripted(&specs).is_empty());
    }
}

#[test]
fn a_share_needs_a_scenario_that_fits_the_cells() {
    assert!(matches!(
        draw(1.5, &experiment_cells()),
        Err(DrawError::Share)
    ));
    assert!(matches!(
        draw(TRAINING_SHARE, &[GORYOS_MIRROR]),
        Err(DrawError::NoScenario)
    ));
    let none = draw(0.0, &[GORYOS_MIRROR]).expect("no share needs no scenario");
    assert_eq!(none.share(), 0.0);
}
