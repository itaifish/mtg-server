//! Every committed line scenario replays, and its line wins.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

use mtg_bot::scenario::replay::{resolve, start};
use mtg_bot::scenario::set::lines;
use mtg_bot::scenario::{Kind, Scenario};
use mtg_bot::turns::seat_turn;
use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::soak::Deck;
use mtg_env::EnvConfig;

/// The fewest scenarios and distinct seeds the set holds.
const MIN_SCENARIOS: usize = 30;
/// The step that casts the spell every line wins with. The last takeover
/// point is the one before its first cast.
const FINISHER_CAST: &str = "cast_spell Grapeshot";
/// The turn of the Storm seat on which every line wins.
const WINNING_TURN: u32 = 2;
/// More threads than this spend their time waiting on the allocator.
const THREADS: usize = 4;

fn deck_of(scenario: &Scenario, seat: Seat) -> Deck {
    match seat {
        Seat::Play => scenario.matchup.first,
        Seat::Draw => scenario.matchup.second,
    }
}

/// What is wrong with `scenario`, if anything.
fn failure(scenario: &Scenario, config: &EnvConfig) -> Option<String> {
    let name = &scenario.name;
    let seed = scenario.fixed_seed()?;
    let last = scenario.steps.last()?;
    let mut env = match start(scenario, seed, config, scenario.steps.len() - 1) {
        Ok(env) => env,
        Err(error) => return Some(error.to_string()),
    };
    let choice = match resolve(&env, last) {
        Ok(choice) => choice,
        Err(error) => return Some(format!("{name}, the last step: {error}")),
    };
    if let Err(error) = env.step(last.seat, choice) {
        return Some(format!("{name}, the last step: {error}"));
    }
    let Some(outcome) = env.outcome() else {
        return Some(format!("{name}: the last step does not end the game"));
    };
    let storm = scenario.storm_seat;
    if outcome.winner != Some(storm) {
        return Some(format!("{name}: {:?} wins", outcome.winner));
    }
    let turn = seat_turn(storm, outcome.turns);
    (turn != WINNING_TURN).then(|| format!("{name}: the Storm seat wins on its turn {turn}"))
}

#[test]
fn the_set_covers_both_seats_from_many_seeds() {
    let lines = lines().expect("the line scenarios parse");
    assert!(lines.len() >= MIN_SCENARIOS, "{} scenarios", lines.len());
    let seeds: BTreeSet<u64> = lines
        .iter()
        .filter_map(|scenario| scenario.fixed_seed())
        .collect();
    assert!(seeds.len() >= MIN_SCENARIOS, "{} seeds", seeds.len());
    let seats: BTreeSet<&str> = lines
        .iter()
        .map(|scenario| scenario.storm_seat.name())
        .collect();
    assert_eq!(seats.len(), Seat::ALL.len());
    for scenario in &lines {
        assert_eq!(scenario.kind(), Kind::Line);
        assert_eq!(deck_of(scenario, scenario.storm_seat), Deck::RubyStorm);
        let takeovers = scenario.takeovers();
        let first = *takeovers.first().expect("a takeover point");
        let last_turn = scenario.last_turn().expect("a last turn");
        assert!(scenario.steps[..first]
            .iter()
            .all(|step| step.turn < last_turn));
        assert!(scenario.steps[first..]
            .iter()
            .all(|step| step.turn == last_turn));
        let last = *takeovers.last().expect("a takeover point");
        assert_eq!(scenario.steps[last].action, FINISHER_CAST);
        assert!(scenario.steps[..last]
            .iter()
            .all(|step| step.action != FINISHER_CAST));
    }
}

#[test]
fn every_line_replays_to_a_win_of_the_storm_seat_on_its_second_turn() {
    let lines: Vec<Arc<Scenario>> = lines().expect("the line scenarios parse");
    let config = EnvConfig::default();
    let next = AtomicUsize::new(0);
    let failures: Vec<String> = thread::scope(|scope| {
        let workers: Vec<_> = (0..THREADS)
            .map(|_| {
                scope.spawn(|| {
                    let mut failures = vec![];
                    while let Some(scenario) = lines.get(next.fetch_add(1, Ordering::Relaxed)) {
                        failures.extend(failure(scenario, &config));
                    }
                    failures
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a worker does not panic"))
            .collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
