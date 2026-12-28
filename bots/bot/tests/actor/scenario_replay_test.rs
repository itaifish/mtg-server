//! How a scripted step picks a candidate, on the first decision of real
//! games.

use mtg_bot::scenario::replay::{resolve, scripted, start, ReplayError, StepError};
use mtg_bot::scenario::text::parse;
use mtg_bot::scenario::{Scenario, Step};
use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::Vocabulary;
use mtg_engine::soak::{Deck, Matchup};
use mtg_env::{preset_lists, Env, EnvConfig};

const MIRROR: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::RubyStorm,
};
/// The seeds searched for an opening hand with two copies of one land.
const SEEDS: u64 = 64;
const UNSCRIPTED_SEED: u64 = 1;
const NO_SUCH_ACTION: &str = "cast_spell No Such Card";

/// A scenario whose one step is for the first decision of its game and
/// names no candidate.
fn unscripted() -> Scenario {
    let env = game(UNSCRIPTED_SEED);
    let seat = env.to_act().expect("a seat decides");
    let turn = env.state().turn_number;
    let text = format!(
        "play: ruby-storm\ndraw: ruby-storm\nstorm: play\ndeal: seed {UNSCRIPTED_SEED}\n\
         t{turn} {}: {NO_SUCH_ACTION}\n",
        seat.name()
    );
    parse("unscripted", &text).expect("the text parses")
}

fn game(seed: u64) -> Env {
    Env::new(&preset_lists(MIRROR), seed, &EnvConfig::default()).expect("the game deals")
}

fn steps_of(env: &Env) -> Vec<Step> {
    let seat = env.to_act().expect("a seat decides");
    (0..env.legal(seat).candidates.len())
        .map(|position| {
            let choice = CandidateIndex(u16::try_from(position).expect("few candidates"));
            scripted(env, seat, choice).expect("the candidate is listed")
        })
        .collect()
}

/// A game whose first decision lists two candidates with one description.
fn game_with_a_repeated_candidate() -> (Env, Step) {
    (0..SEEDS)
        .map(game)
        .find_map(|env| {
            let repeated = steps_of(&env)
                .into_iter()
                .find(|step| step.pick == Some(2))?;
            Some((env, repeated))
        })
        .expect("one of the seeds deals two copies of a card the seat can play")
}

#[test]
fn every_candidate_has_a_step_that_picks_it_back() {
    for seed in 0..4 {
        let env = game(seed);
        for (position, step) in steps_of(&env).iter().enumerate() {
            let choice = resolve(&env, step).expect("the step resolves");
            assert_eq!(usize::from(choice.0), position, "seed {seed}: {step:?}");
        }
    }
}

#[test]
fn a_step_for_another_seat_or_turn_is_refused() {
    let env = game(0);
    let step = steps_of(&env).remove(0);
    let other_seat = Step {
        seat: step.seat.opponent(),
        ..step.clone()
    };
    assert!(matches!(
        resolve(&env, &other_seat),
        Err(StepError::Seat { .. })
    ));
    let other_turn = Step {
        turn: step.turn + 1,
        ..step
    };
    assert!(matches!(
        resolve(&env, &other_turn),
        Err(StepError::Turn { .. })
    ));
}

#[test]
fn a_step_that_matches_nothing_lists_the_candidates() {
    let env = game(0);
    let step = Step {
        seat: env.to_act().expect("a seat decides"),
        turn: env.state().turn_number,
        action: NO_SUCH_ACTION.to_owned(),
        pick: None,
    };
    let Err(StepError::NoMatch { legal, .. }) = resolve(&env, &step) else {
        panic!("the step matches nothing");
    };
    assert!(legal.contains("pass_priority"), "{legal}");
}

#[test]
fn a_step_that_matches_two_candidates_needs_a_pick_in_range() {
    let (env, second) = game_with_a_repeated_candidate();
    let no_pick = Step {
        pick: None,
        ..second.clone()
    };
    assert!(matches!(
        resolve(&env, &no_pick),
        Err(StepError::Ambiguous { .. })
    ));
    let first = Step {
        pick: Some(1),
        ..second.clone()
    };
    let picks = [&first, &second].map(|step| resolve(&env, step).expect("the pick resolves"));
    assert_ne!(picks[0], picks[1]);
    let matches = steps_of(&env)
        .iter()
        .filter(|step| step.action == second.action)
        .count();
    let past = Step {
        pick: Some(matches + 1),
        ..second
    };
    assert!(matches!(resolve(&env, &past), Err(StepError::Pick { .. })));
}

#[test]
fn a_scenario_with_no_fill_list_fails_at_a_step_that_does_not_match() {
    let scenario = unscripted();
    let config = EnvConfig::default();
    assert!(start(&scenario, UNSCRIPTED_SEED, &config, 0).is_err());
    let error = start(&scenario, UNSCRIPTED_SEED, &config, 1).expect_err("no candidate");
    assert!(
        matches!(
            error,
            ReplayError::Step {
                number: 1,
                source: StepError::NoMatch { .. },
                ..
            }
        ),
        "{error}"
    );
    assert!(matches!(
        start(&scenario, UNSCRIPTED_SEED, &config, 2),
        Err(ReplayError::Takeover {
            steps: 1,
            takeover: 2,
            ..
        })
    ));
}
