//! The reward and scenario flags of `mtg-bot actor`.

use clap::Parser;
use mtg_bot::reward::RewardSettings;
use mtg_bot::scenario::draw::DrawError;

use super::{cells, mode, reward, scenarios, ActorArgs};
use crate::{Cli, Command};

const BASE: [&str; 6] = [
    "mtg-bot",
    "actor",
    "--run-id",
    "run",
    "--actor-id",
    "actor-0",
];
const PROBE: [&str; 6] = [
    "--mode",
    "probe",
    "--probe-deck",
    "ruby-storm",
    "--probe-opponent",
    "checkpoint:run-u00000001",
];
const SPEED_BONUS_FLAG: &str = "--speed-bonus";
const LIFE_BONUS_FLAG: &str = "--life-bonus";
const SCENARIO_SHARE_FLAG: &str = "--scenario-share";
/// The values the PPO steps pass, as the command line writes them and as
/// the actor reads them.
const SPEED_BONUS_TEXT: &str = "0.1";
const SPEED_BONUS: f32 = 0.1;
const LIFE_BONUS_TEXT: &str = "0.05";
const LIFE_BONUS: f32 = 0.05;
const SCENARIO_SHARE_TEXT: &str = "0.15";
const SCENARIO_SHARE: f64 = 0.15;
const NO_SHARE: f64 = 0.0;
const TRAINING_SHARE: [&str; 2] = [SCENARIO_SHARE_FLAG, SCENARIO_SHARE_TEXT];
const TRAINING_REWARD: [&str; 4] = [
    SPEED_BONUS_FLAG,
    SPEED_BONUS_TEXT,
    LIFE_BONUS_FLAG,
    LIFE_BONUS_TEXT,
];
/// Bonuses that sum to 1 leave a win no reward for the result.
const WHOLE_REWARD_AS_BONUS: [&str; 4] = [SPEED_BONUS_FLAG, "0.7", LIFE_BONUS_FLAG, "0.3"];
const NEGATIVE_BONUS: [&str; 1] = ["--life-bonus=-0.1"];
/// No scenario is written for the Esper Goryo's mirror.
const CELL_WITH_NO_SCENARIO: [&str; 2] = ["--cell", "esper-goryos/esper-goryos"];

fn args(flags: &[&str]) -> ActorArgs {
    let line = BASE.iter().chain(flags);
    let Command::Actor(args) = Cli::try_parse_from(line).expect("the line parses").command else {
        panic!("the line starts the actor");
    };
    *args
}

fn share(flags: &[&str]) -> anyhow::Result<f64> {
    let args = args(flags);
    let draw = scenarios(&args, &mode(&args)?, &cells(&args)?)?;
    Ok(draw.share())
}

#[test]
fn an_actor_with_no_flag_scores_by_the_result_and_plays_no_scenario() {
    assert_eq!(reward(&args(&[])), Ok(RewardSettings::default()));
    assert_eq!(share(&[]).expect("no scenario"), NO_SHARE);
}

#[test]
fn the_training_flags_set_the_bonuses_and_the_scenario_share() {
    let settings = reward(&args(&TRAINING_REWARD)).expect("the bonuses are valid");
    assert_eq!(settings.speed_bonus(), SPEED_BONUS);
    assert_eq!(settings.life_bonus(), LIFE_BONUS);
    assert_eq!(
        share(&TRAINING_SHARE).expect("the scenarios load"),
        SCENARIO_SHARE
    );
}

#[test]
fn bonuses_that_leave_a_win_nothing_stop_the_actor() {
    assert!(reward(&args(&WHOLE_REWARD_AS_BONUS)).is_err());
    assert!(reward(&args(&NEGATIVE_BONUS)).is_err());
}

#[test]
fn a_probe_takes_the_reward_and_refuses_scenarios() {
    let flags: Vec<&str> = PROBE.iter().chain(&TRAINING_REWARD).copied().collect();
    assert!(reward(&args(&flags)).is_ok());
    assert_eq!(share(&flags).expect("no scenario"), NO_SHARE);
    let with_share: Vec<&str> = flags.iter().chain(&TRAINING_SHARE).copied().collect();
    let error = share(&with_share).expect_err("a probe plays no scenario");
    assert_eq!(error.downcast_ref::<DrawError>(), Some(&DrawError::Mode));
}

#[test]
fn a_share_with_no_scenario_for_the_cells_stops_the_actor() {
    let flags: Vec<&str> = CELL_WITH_NO_SCENARIO
        .iter()
        .chain(&TRAINING_SHARE)
        .copied()
        .collect();
    let error = share(&flags).expect_err("no scenario fits");
    assert_eq!(
        error.downcast_ref::<DrawError>(),
        Some(&DrawError::NoScenario)
    );
}
