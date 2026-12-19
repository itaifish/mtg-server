//! Plays seeded soak games, logs every action the bot takes once the game
//! has started, and rebuilds each game from its starting state and log.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

use serde_json::Value;

use super::action::LoggedAction;
use super::replay::{has_started, replay, GameLog};
use crate::game::state::{GameState, GameStatus};
use crate::soak::{new_lobby, Bot, Lobby, Matchup, Style, MATCHUPS, TURN_CAP};

const STYLES: [Style; 3] = [Style::Classic, Style::Extended, Style::Purposeful];
/// One game of every matchup in every style.
fn games_per_seed() -> usize {
    MATCHUPS.len() * STYLES.len()
}

/// One game of every matchup, with the style changing from one matchup to
/// the next.
fn sample_games() -> usize {
    MATCHUPS.len()
}
/// 1080 games: ten seeds of every matchup in every style.
const FULL_SEEDS: usize = 10;
const FIRST_SEED: u64 = 1;
const MIN_FULL_GAMES: usize = 1000;
const MAX_STEPS: u32 = 100_000;
/// The sample games stop after this many steps, which takes each one well
/// past the opening turns. The full run plays every game to its end.
const SAMPLE_STEP_LIMIT: u32 = 400;
/// A bot failure leaves a game without a complete log. The soak tests report
/// those failures, so this test only needs most games to finish.
const MIN_REPLAYED_SHARE: f64 = 0.95;

struct Played {
    log: GameLog,
    end: GameState,
}

/// The state as the store reads it back.
fn stored<T: serde::Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    serde_json::from_value(serde_json::to_value(value).expect("serializes")).expect("deserializes")
}

fn as_json(state: &GameState) -> Value {
    serde_json::to_value(state).expect("the state serializes")
}

/// `None` when the bot fails or panics, since then the state may hold a
/// half-applied action that no log entry describes.
/// The matchup, the style and the seed of game number `game`. The games of
/// one seed play every matchup in every style once.
fn plan(game: usize) -> (Matchup, Style, u64) {
    let matchup = game % MATCHUPS.len();
    let round = game / MATCHUPS.len();
    let style = STYLES[(round + matchup) % STYLES.len()];
    let seed = FIRST_SEED + (game / games_per_seed()) as u64;
    (MATCHUPS[matchup], style, seed)
}

fn play_logged(game: usize, step_limit: u32) -> Option<Played> {
    let (matchup, style, seed) = plan(game);
    let Lobby { mut state, .. } = new_lobby(matchup, seed, style);
    let mut bot = Bot::new(seed, style);
    let mut start: Option<(GameState, usize)> = None;
    for _ in 0..step_limit {
        if state.status == GameStatus::Finished || state.turn_number > TURN_CAP {
            break;
        }
        let step = catch_unwind(AssertUnwindSafe(|| bot.step(&mut state))).ok()?;
        let acted = step.ok()?.is_some();
        if start.is_none() && has_started(state.status) {
            start = Some((stored(&state), bot.log.len()));
        }
        if !acted {
            break;
        }
    }
    let (starting_state, first_logged) = start?;
    let actions: Vec<LoggedAction> = stored(&bot.log[first_logged..].to_vec());
    Some(Played {
        log: GameLog {
            starting_state,
            actions,
        },
        end: state,
    })
}

enum Outcome {
    Replayed {
        actions: usize,
    },
    /// The bot failed, so the game has no complete log.
    Skipped,
    Mismatch(String),
}

fn check(game: usize, step_limit: u32) -> Outcome {
    let Some(played) = play_logged(game, step_limit) else {
        return Outcome::Skipped;
    };
    match replay(&played.log) {
        Ok(state) if as_json(&state) == as_json(&played.end) => Outcome::Replayed {
            actions: played.log.actions.len(),
        },
        Ok(_) => Outcome::Mismatch(format!("game {game} rebuilt a different state")),
        Err(error) => Outcome::Mismatch(format!("game {game}: {error}")),
    }
}

/// Plays `games` games for up to `step_limit` steps each and checks that
/// each one that the bot played without a failure replays.
fn replays_every_game(games: usize, step_limit: u32) {
    let next = AtomicUsize::new(0);
    let outcomes = Mutex::new(vec![]);
    let workers = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let game = next.fetch_add(1, Ordering::Relaxed);
                if game >= games {
                    break;
                }
                let outcome = check(game, step_limit);
                outcomes.lock().expect("outcomes poisoned").push(outcome);
            });
        }
    });
    let outcomes = outcomes.into_inner().expect("outcomes poisoned");
    let mismatches: Vec<&String> = outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            Outcome::Mismatch(reason) => Some(reason),
            _ => None,
        })
        .collect();
    assert!(
        mismatches.is_empty(),
        "games that did not replay: {mismatches:?}"
    );
    let replayed: Vec<usize> = outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            Outcome::Replayed { actions } => Some(*actions),
            _ => None,
        })
        .collect();
    assert!(
        replayed.len() as f64 >= games as f64 * MIN_REPLAYED_SHARE,
        "only {} of {games} games played without a bot failure",
        replayed.len()
    );
    assert!(
        replayed.iter().all(|actions| *actions > 0),
        "a game logged no actions"
    );
    println!(
        "{} of {games} games replayed {} logged actions",
        replayed.len(),
        replayed.iter().sum::<usize>()
    );
}

#[test]
fn the_games_of_one_seed_play_every_matchup_in_every_style() {
    let planned: BTreeSet<(Matchup, Style)> = (0..games_per_seed())
        .map(plan)
        .map(|(matchup, style, _)| (matchup, style))
        .collect();
    let every: BTreeSet<(Matchup, Style)> = MATCHUPS
        .iter()
        .flat_map(|matchup| STYLES.iter().map(|style| (*matchup, *style)))
        .collect();

    let sample_styles: BTreeSet<Style> = (0..sample_games()).map(|game| plan(game).1).collect();

    assert_eq!(planned, every);
    assert_eq!(sample_styles, BTreeSet::from(STYLES));
}

#[test]
fn sample_soak_games_replay_from_the_starting_state_and_log() {
    replays_every_game(sample_games(), SAMPLE_STEP_LIMIT);
}

/// Run with `cargo test --release -- --ignored replay --nocapture`.
#[test]
#[ignore = "plays 1080 games; run in release"]
fn full_soak_games_replay_from_the_starting_state_and_log() {
    replays_every_game(games_per_seed() * FULL_SEEDS, MAX_STEPS);
}

#[test]
fn the_full_replay_plays_at_least_the_minimum_number_of_games() {
    assert!(games_per_seed() * FULL_SEEDS >= MIN_FULL_GAMES);
}
