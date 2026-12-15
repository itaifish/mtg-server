//! Plays seeded soak games, logs every action the bot takes once the game
//! has started, and rebuilds each game from its starting state and log.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

use serde_json::Value;

use super::action::LoggedAction;
use super::replay::{has_started, replay, GameLog};
use crate::game::state::{GameState, GameStatus};
use crate::soak::{new_lobby, Bot, Lobby, Style, MATCHUPS, TURN_CAP};

/// Five seeds of every matchup in both styles.
const SAMPLE_GAMES: usize = 40;
const FULL_GAMES: usize = 1000;
const STYLES: [Style; 2] = [Style::Classic, Style::Extended];
const FIRST_SEED: u64 = 1;
const MAX_STEPS: u32 = 100_000;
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
fn play_logged(game: usize) -> Option<Played> {
    let matchup = MATCHUPS[game % MATCHUPS.len()];
    let style = STYLES[(game / MATCHUPS.len()) % STYLES.len()];
    let seed = FIRST_SEED + (game / (MATCHUPS.len() * STYLES.len())) as u64;
    let Lobby { mut state, .. } = new_lobby(matchup, seed, style);
    let mut bot = Bot::new(seed, style);
    let mut start: Option<(GameState, usize)> = None;
    for _ in 0..MAX_STEPS {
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

fn check(game: usize) -> Outcome {
    let Some(played) = play_logged(game) else {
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

/// Plays `games` games and checks that each one that ran to the end replays.
fn replays_every_game(games: usize) {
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
                let outcome = check(game);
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
        "only {} of {games} games ran to the end",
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
fn sample_soak_games_replay_from_the_starting_state_and_log() {
    replays_every_game(SAMPLE_GAMES);
}

/// Run with `cargo test --release -- --ignored replay --nocapture`.
#[test]
#[ignore = "plays 1000 games; run in release"]
fn full_soak_games_replay_from_the_starting_state_and_log() {
    replays_every_game(FULL_GAMES);
}
