//! Random play: every decision takes a uniformly random listed candidate,
//! drawn from the policy stream as the contract's `policy_uniform` defines
//! it, so a game replays from its seed alone.

use mtg_bots_contract::sampling::policy_uniform;
use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::Seat;
use mtg_engine::soak::{Deck, Matchup, SeatList, DECK_NAMES};

use crate::config::EnvConfig;
use crate::env::{Env, Outcome, StepOutcome};
use crate::fault::EnvFault;

/// Every matchup of two of the 23 preset decks, mirrors included.
pub fn every_matchup() -> Vec<Matchup> {
    DECK_NAMES
        .iter()
        .flat_map(|(_, first)| {
            DECK_NAMES.iter().map(|(_, second)| Matchup {
                first: *first,
                second: *second,
            })
        })
        .collect()
}

/// The four seat-cells of the first experiment's pairing.
pub fn experiment_cells() -> Vec<Matchup> {
    let decks = [Deck::RubyStorm, Deck::EsperGoryos];
    decks
        .iter()
        .flat_map(|first| {
            decks.iter().map(|second| Matchup {
                first: *first,
                second: *second,
            })
        })
        .collect()
}

/// The candidate a uniform policy takes from `count` candidates.
pub fn uniform_choice(env: &Env, seat: Seat, count: usize) -> CandidateIndex {
    let draw = policy_uniform(env.policy_seed(), seat, env.game_step());
    let index = ((draw * count as f64) as usize).min(count.saturating_sub(1));
    CandidateIndex(u16::try_from(index).unwrap_or(u16::MAX))
}

/// Plays one game of `lists` with the uniform policy. `observer` sees the
/// game before each policy decision.
pub fn play_random(
    lists: &[SeatList; 2],
    seed: u64,
    config: &EnvConfig,
    mut observer: impl FnMut(&Env),
) -> (Option<Env>, Result<Outcome, EnvFault>) {
    let mut env = match Env::new(lists, seed, config) {
        Ok(env) => env,
        Err(fault) => return (None, Err(fault)),
    };
    loop {
        if let Some(outcome) = env.outcome() {
            return (Some(env), Ok(outcome));
        }
        let Some(seat) = env.to_act() else {
            let outcome = Outcome {
                winner: None,
                turn_cap: false,
                turns: env.state().turn_number,
            };
            return (Some(env), Ok(outcome));
        };
        observer(&env);
        let count = env.legal(seat).candidates.len();
        let choice = uniform_choice(&env, seat, count);
        match env.step(seat, choice) {
            Ok(StepOutcome::Finished(outcome)) => return (Some(env), Ok(outcome)),
            Ok(StepOutcome::Decide(_)) => {}
            Err(fault) => return (Some(env), Err(fault)),
        }
    }
}
