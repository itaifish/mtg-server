use mtg_bots_contract::view::CandidateIndex;
use mtg_env::fuzz::play_random;
use mtg_env::{preset_lists, Env, EnvConfig, EnvFault};

use crate::corpus::{experiment, games, smoke};

/// The first candidate, which finishes an action one sub-point at a time.
const FIRST: CandidateIndex = CandidateIndex(0);

/// Takes candidate `index` on a copy of the game, then the first candidate
/// until the action is complete. A refusal or a dead end is a fault.
fn complete(env: &Env, index: u16) -> Result<(), EnvFault> {
    let mut copy = env.clone();
    let seat = copy.to_act().expect("a seat acts");
    copy.step(seat, CandidateIndex(index))?;
    while copy.in_action() && copy.to_act() == Some(seat) {
        copy.step(seat, FIRST)?;
    }
    Ok(())
}

/// Every candidate of a sampled decision point has a completion the engine
/// accepts: the oracle never lists a choice the engine would refuse.
fn every_listed_candidate_is_accepted(matchups: Vec<mtg_env::Matchup>, every: u64) -> Vec<String> {
    let config = EnvConfig::default();
    let mut faults = vec![];
    let mut checked = 0;
    for matchup in matchups {
        for seed in 0..games(1) {
            let mut step = 0u64;
            let (_, _) = play_random(&preset_lists(matchup), seed, &config, |env| {
                step += 1;
                if !step.is_multiple_of(every) {
                    return;
                }
                let seat = env.to_act().expect("a seat acts");
                let count = env.legal(seat).candidates.len();
                for index in 0..u16::try_from(count).expect("a point has few candidates") {
                    checked += 1;
                    if let Err(fault) = complete(env, index) {
                        faults.push(format!(
                            "{matchup:?} seed {seed} step {step} candidate {index}: {fault}"
                        ));
                    }
                }
            });
        }
    }
    assert!(checked > 0);
    faults
}

/// How often the test checks a decision point, one in this many.
const SAMPLE_EVERY: u64 = 3;

#[test]
fn listed_candidates_of_the_experiment_decks_are_accepted() {
    let faults = every_listed_candidate_is_accepted(experiment(), SAMPLE_EVERY);
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Boros Energy and Eldrazi Tron have known disagreements, which the test
/// prints rather than fails on.
#[test]
fn listed_candidates_of_the_smoke_decks_are_reported() {
    for fault in every_listed_candidate_is_accepted(smoke(), SAMPLE_EVERY) {
        println!("{fault}");
    }
}
