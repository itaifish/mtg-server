//! Scenario games for the tests: a game of a line scenario that takes over
//! one step before the win, and that game won by its one decision.

use std::sync::Arc;

use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::game::{FinishedGame, Game, GameSettings, GameSpec, ScenarioStart, SeatPlan};
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::players::Player;
use mtg_bot::policy::Act;
use mtg_bot::reward::RewardSettings;
use mtg_bot::scenario::set::lines;
use mtg_bot::scenario::Scenario;
use mtg_bot::seeds::episode_id;
use mtg_bots_contract::view::CandidateIndex;
use mtg_env::EnvConfig;

use crate::support::checkpoint;

pub const POLICY_SEED: u64 = 77;

pub fn settings(reward: RewardSettings) -> GameSettings {
    GameSettings {
        env: EnvConfig::default(),
        search_steps: DEFAULT_MAX_STEPS,
        encoder: GameEncoder::default(),
        reward,
    }
}

/// A game of `scenario` with a recorded checkpoint in both seats.
pub fn spec(scenario: Arc<Scenario>, game_seed: u64, takeover: usize) -> GameSpec {
    let plan = SeatPlan {
        player: Player::Checkpoint(checkpoint(1)),
        record: true,
    };
    GameSpec {
        matchup: scenario.matchup,
        game_seed,
        episode_id: episode_id(0, &[scenario.name.as_bytes()]),
        seats: [plan.clone(), plan],
        scenario: Some(ScenarioStart {
            scenario,
            takeover,
            policy_seed: POLICY_SEED,
        }),
    }
}

/// The first committed line whose last step is a decision of the Storm
/// seat. Other lines end with the other seat passing priority.
pub fn first_line() -> Arc<Scenario> {
    lines()
        .expect("the line scenarios parse")
        .into_iter()
        .find(|scenario| {
            scenario
                .steps
                .last()
                .is_some_and(|step| step.seat == scenario.storm_seat)
        })
        .expect("a committed line ends with a step of the Storm seat")
}

/// A game of `scenario` that takes over one step before the win.
pub fn last_step_game(scenario: &Arc<Scenario>, reward: RewardSettings) -> Game {
    let seed = scenario.fixed_seed().expect("a line fixes its seed");
    let spec = spec(scenario.clone(), seed, scenario.steps.len() - 1);
    let mut game = Game::new(spec, &settings(reward)).expect("the scenario replays");
    game.advance().expect("the game advances");
    game
}

/// The finished game in which the network's one decision is the winning
/// step, found by trying each candidate.
pub fn won_by_one_decision(scenario: &Arc<Scenario>, reward: RewardSettings) -> FinishedGame {
    let candidates = last_step_game(scenario, reward)
        .pending()
        .expect("the Storm seat decides")
        .row
        .candidates()
        .len();
    (0..candidates)
        .find_map(|action| {
            let mut game = last_step_game(scenario, reward);
            let act = Act {
                action: CandidateIndex(u16::try_from(action).expect("few candidates")),
                logp: -1.0,
                value: 0.0,
            };
            game.resolve(Ok(act)).ok()?;
            game.advance().ok()?;
            let finished = game.is_over().then(|| game.finish().ok()).flatten()?;
            (finished.outcome.winner == Some(scenario.storm_seat)).then_some(finished)
        })
        .expect("one candidate is the winning step")
}
