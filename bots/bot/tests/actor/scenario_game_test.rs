//! A game that starts from a scenario: the scripted steps write no rows,
//! and the rows after the takeover carry the reward.

use std::sync::Arc;

use mtg_bot::game::{Failure, Game, GameError};
use mtg_bot::reward::RewardSettings;
use mtg_bot::scenario::set::recipes;
use mtg_bot::scenario::Step;
use mtg_bots_contract::episode::{EpisodeEnd, Reward};
use mtg_bots_contract::sampling::policy_uniform;
use mtg_bots_contract::vocab::Seat;
use mtg_engine::soak::{Deck, Matchup};

use crate::scenario_support::{
    first_line, last_step_game, settings, spec, won_by_one_decision, POLICY_SEED,
};

const RECIPE_SEED: u64 = 5;
const SPEED_BONUS: f32 = 0.10;
const LIFE_BONUS: f32 = 0.05;
/// A win on the second turn earns the whole speed bonus, and the life bonus
/// decides the rest.
const LEAST_TURN_TWO_WIN: f32 = 1.0 - LIFE_BONUS;
const TOLERANCE: f32 = 1e-6;
const MIRROR: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::RubyStorm,
};

#[test]
fn the_scripted_steps_write_no_rows_and_are_not_decisions_of_the_players() {
    let scenario = first_line();
    let game = last_step_game(&scenario, RewardSettings::default());
    assert_eq!(game.decisions(), [0, 0]);
    let scripted: u32 = game.env().counts().policy.iter().sum();
    assert_eq!(scripted as usize, scenario.steps.len() - 1);

    let finished = won_by_one_decision(&scenario, RewardSettings::default());
    let storm = scenario.storm_seat;
    let mut decisions = [0, 0];
    decisions[storm.index()] = 1;
    assert_eq!(finished.decisions, decisions);
    assert!(finished.scripted_actions > 0);
    assert!(finished.scripted_actions < finished.actions.len());
    assert!(finished.last_turn_spells > 0);
    let [episode] = finished.episodes.as_slice() else {
        panic!("only the seat that decided has an episode");
    };
    assert_eq!(episode.game().seat, storm);
    assert_eq!(episode.game().policy_seed, POLICY_SEED);
    assert_eq!(Some(episode.game().game_seed), scenario.fixed_seed());
    assert_eq!(episode.steps().len(), 1);
    let first = episode.steps().decisions().next().expect("one decision");
    assert_eq!(first.game_step(), game.env().game_step());
    assert!(first.game_step() > 0);
    assert_eq!(episode.end(), EpisodeEnd::Terminal(Reward::WIN));
}

#[test]
fn a_win_after_the_takeover_earns_the_speed_bonus() {
    let scenario = first_line();
    let reward = RewardSettings::new(SPEED_BONUS, LIFE_BONUS).expect("the bonuses are valid");
    let finished = won_by_one_decision(&scenario, reward);
    let value = finished.episodes[0].end().reward();
    assert!(value >= LEAST_TURN_TWO_WIN - TOLERANCE, "{value}");
    assert!(value <= Reward::MAX, "{value}");
}

#[test]
fn the_policy_stream_of_a_scenario_game_is_the_one_its_start_names() {
    let scenario = first_line();
    let game = last_step_game(&scenario, RewardSettings::default());
    let pending = game.pending().expect("the Storm seat decides");
    let expected = policy_uniform(POLICY_SEED, scenario.storm_seat, game.env().game_step());
    assert_eq!(pending.uniform, expected);
}

#[test]
fn a_recipe_game_starts_at_a_decision_of_the_storm_seat() {
    let all = recipes().expect("the recipe file parses");
    for recipe in &all.recipes {
        for opening in all.openings_for(Deck::RubyStorm, Seat::Play) {
            let scenario = Arc::new(recipe.scenario(MIRROR, Seat::Draw, opening));
            for takeover in scenario.takeovers() {
                let spec = spec(scenario.clone(), RECIPE_SEED, takeover);
                let mut game = Game::new(spec, &settings(RewardSettings::default()))
                    .expect("the recipe replays");
                game.advance().expect("the game advances");
                assert!(game.pending().is_some());
                assert_eq!(game.env().to_act(), Some(Seat::Draw));
                assert_eq!(game.decisions(), [0, 0]);
            }
        }
    }
}

#[test]
fn a_scenario_that_does_not_replay_gives_the_game_up_as_a_bug() {
    let scenario = first_line();
    let mut broken = (*scenario).clone();
    broken.steps[0] = Step {
        action: "cast_spell No Such Card".to_owned(),
        ..broken.steps[0].clone()
    };
    let seed = broken.fixed_seed().expect("a line fixes its seed");
    let takeover = broken.steps.len() - 1;
    let spec = spec(Arc::new(broken), seed, takeover);
    let Err(error) = Game::new(spec, &settings(RewardSettings::default())) else {
        panic!("the scenario does not replay");
    };
    assert!(matches!(error, GameError::Scenario(_)), "{error}");
    assert_eq!(error.failure(), Failure::Bug);
}
