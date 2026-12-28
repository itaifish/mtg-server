//! Writes the line scenarios of `bots/bot/scenarios` from the deals listed
//! in `fixtures/storm_t2_deals.txt`. Run it in a release build:
//! `cargo test --release -p mtg-bot --test actor scenario_generate -- --ignored --nocapture`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use mtg_bot::decks::{cell_label, parse_cell};
use mtg_bot::scenario::replay::{resolve, start};
use mtg_bot::scenario::text::{render, COMMENT};
use mtg_bot::scenario::{Deal, Scenario};
use mtg_bot::turns::game_turn;
use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::soak::Matchup;
use mtg_env::{preset_lists, Env, EnvConfig};

use crate::scenario_search::{Search, Verdict};

const DEALS: &str = "tests/actor/fixtures/storm_t2_deals.txt";
const SCENARIO_DIR: &str = "scenarios";
const SCENARIO_EXTENSION: &str = "scenario";
/// The Storm seat must win by this turn of that seat.
const KILL_TURN: u32 = 2;
/// The positions one search may visit. The deals of the fixture were found
/// within 10,000.
const BUDGET: u64 = 20_000;
const BUDGET_VARIABLE: &str = "MTG_SCENARIO_BUDGET";
/// More threads than this spend their time waiting on the allocator.
const THREADS: usize = 4;
const THREADS_VARIABLE: &str = "MTG_SCENARIO_THREADS";
const DEALS_VARIABLE: &str = "MTG_SCENARIO_DEALS";

struct Job {
    matchup: Matchup,
    seat: Seat,
    seed: u64,
}

/// The jobs of a deals file: `<play deck>/<draw deck> <storm seat> <seed>`
/// lines.
fn jobs(text: &str) -> Vec<Job> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(COMMENT))
        .map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [cell, seat, seed] = fields.as_slice() else {
                panic!("{line:?} is not `<play deck>/<draw deck> <seat> <seed>`");
            };
            Job {
                matchup: parse_cell(cell).unwrap_or_else(|| panic!("{cell} is not a seat-cell")),
                seat: Seat::from_name(seat).unwrap_or_else(|_| panic!("{seat} is not a seat")),
                seed: seed
                    .parse()
                    .unwrap_or_else(|_| panic!("{seed} is not a seed")),
            }
        })
        .collect()
}

/// The number in the environment variable `name`, if it holds one.
fn setting<T: FromStr>(name: &str) -> Option<T> {
    env::var(name).ok().and_then(|value| value.parse().ok())
}

fn file_name(job: &Job) -> String {
    format!(
        "{}_{}_{}_{}",
        job.matchup.first.preset_id(),
        job.matchup.second.preset_id(),
        job.seat.name(),
        job.seed
    )
}

/// The scenario of a kill the search finds for `job`, checked by a replay.
fn scenario(job: &Job, budget: u64, config: &EnvConfig) -> Option<Scenario> {
    let env = Env::new(&preset_lists(job.matchup), job.seed, config).expect("the game deals");
    let last_turn = game_turn(job.seat, KILL_TURN);
    let mut search = Search::new(job.seat, last_turn, budget);
    let Verdict::Kill(steps) = search.run(&env, &mut vec![]) else {
        return None;
    };
    let scenario = Scenario {
        name: file_name(job),
        opponent_opening: None,
        matchup: job.matchup,
        storm_seat: job.seat,
        deal: Deal::Seed(job.seed),
        steps,
        marked_takeovers: vec![],
        fill: [vec![], vec![]],
    };
    let last = scenario.steps.last()?;
    let mut replayed = start(&scenario, job.seed, config, scenario.steps.len() - 1)
        .unwrap_or_else(|error| panic!("the line found does not replay: {error}"));
    let choice = resolve(&replayed, last).expect("the last step resolves");
    replayed
        .step(last.seat, choice)
        .expect("the last step applies");
    let outcome = replayed.outcome().expect("the line ends the game");
    assert_eq!(outcome.winner, Some(job.seat));
    assert_eq!(outcome.turns, last_turn);
    Some(scenario)
}

fn comment(job: &Job, scenario: &Scenario) -> Vec<String> {
    vec![
        format!(
            "{}, seed {}. The {} seat plays Ruby Storm and wins on its turn {KILL_TURN},",
            cell_label(job.matchup),
            job.seed,
            job.seat.name()
        ),
        format!(
            "game turn {}, in {} steps. The other seat plays a land each turn and passes.",
            game_turn(job.seat, KILL_TURN),
            scenario.steps.len()
        ),
        "Written by bots/bot/tests/actor/scenario_generate_test.rs.".to_owned(),
    ]
}

#[test]
#[ignore = "writes the scenario files; a search takes up to minutes"]
fn write_the_line_scenarios() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let deals = env::var_os(DEALS_VARIABLE).map_or_else(|| root.join(DEALS), PathBuf::from);
    let budget = setting(BUDGET_VARIABLE).unwrap_or(BUDGET);
    let threads = setting(THREADS_VARIABLE).unwrap_or(THREADS);
    let jobs = jobs(&fs::read_to_string(&deals).expect("the deals file reads"));
    let config = EnvConfig::default();
    let next = AtomicUsize::new(0);
    let written = AtomicUsize::new(0);
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = file_name(job);
                    let Some(scenario) = scenario(job, budget, &config) else {
                        println!("{name}: no kill within {budget} positions");
                        continue;
                    };
                    let path = root
                        .join(SCENARIO_DIR)
                        .join(&name)
                        .with_extension(SCENARIO_EXTENSION);
                    fs::write(&path, render(&scenario, &comment(job, &scenario)))
                        .expect("the scenario file writes");
                    written.fetch_add(1, Ordering::Relaxed);
                    println!("{name}: {} steps", scenario.steps.len());
                }
            });
        }
    });
    println!(
        "wrote {} scenarios of {} deals",
        written.load(Ordering::Relaxed),
        jobs.len()
    );
}
