use std::panic::{catch_unwind, AssertUnwindSafe};

use serde_json::Value;

use super::env;
use super::matchup::Deck;
use super::summary::{print_anomaly_seeds, print_capped_seeds};
use super::{new_lobby, soak_matchups, Bot, Lobby, Matchup, Style, TOOLBOX_MATCHUPS, TURN_CAP};
use crate::game::state::{GameState, GameStatus};
use crate::store::action::LoggedAction;
use crate::store::replay::{has_started, replay, GameLog};

/// Seeds per matchup in the ignored soak: 3240 games in all.
const SEEDS_PER_MATCHUP: u64 = 120;
const FIRST_SEED: u64 = 1;
/// The seed of the sample game of each matchup.
const SAMPLE_SEED: u64 = 2;
/// The matchups the sample plays before the mirror.
const SAMPLE_MATCHUPS: usize = 1;
const REPLAY_SEEDS_PER_MATCHUP: u64 = 5;
const MAX_STEPS: u32 = 100_000;
const OTHER_DECKS: usize = 13;
const REPLAYED_SHARE_NUMERATOR: usize = 19;
const REPLAYED_SHARE_DENOMINATOR: usize = 20;
const STYLES: [Style; 3] = [Style::Classic, Style::Extended, Style::Purposeful];

/// Run with `cargo test --release -- --ignored soak_toolbox --nocapture`.
#[test]
#[ignore = "plays 3240 games; run in release"]
fn soak_toolbox_matchups_play_cleanly() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, reports) = soak_matchups(&TOOLBOX_MATCHUPS, first, seeds, env::styles());
    println!("{summary}");
    print_capped_seeds(&reports);
    print_anomaly_seeds(&reports);
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

fn play_sample(matchups: &[Matchup]) {
    let (summary, reports) = soak_matchups(matchups, SAMPLE_SEED, 1, env::styles());
    println!("{summary}");
    print_capped_seeds(&reports);
    print_anomaly_seeds(&reports);
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

/// One game of the first matchup and one of the mirror in the default
/// Mixed style, on every build. The ignored soak plays every matchup.
#[test]
fn soak_toolbox_sample_plays_the_first_matchup_and_the_mirror_cleanly() {
    let mirror = TOOLBOX_MATCHUPS.len() - 1;
    let mut sample = TOOLBOX_MATCHUPS[..SAMPLE_MATCHUPS].to_vec();
    sample.push(TOOLBOX_MATCHUPS[mirror]);
    play_sample(&sample);
}

/// The state as the store reads it back.
fn stored<T: serde::Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    serde_json::from_value(serde_json::to_value(value).expect("serializes")).expect("deserializes")
}

fn as_json(state: &GameState) -> Value {
    serde_json::to_value(state).expect("the state serializes")
}

/// Plays one logged game and rebuilds it from the starting state and the
/// actions the bot took. `None` when the bot failed, since the state can
/// then hold a half-applied action that no log entry names.
fn replay_game(matchup: Matchup, style: Style, seed: u64) -> Option<bool> {
    let Lobby { mut state, .. } = new_lobby(matchup, seed, style);
    let mut bot = Bot::new(seed, style);
    let mut start: Option<(GameState, usize)> = None;
    for _ in 0..MAX_STEPS {
        if state.status == GameStatus::Finished || state.turn_number > TURN_CAP {
            break;
        }
        let acted = catch_unwind(AssertUnwindSafe(|| bot.step(&mut state)))
            .ok()?
            .ok()?
            .is_some();
        if start.is_none() && has_started(state.status) {
            start = Some((stored(&state), bot.log.len()));
        }
        if !acted {
            break;
        }
    }
    let (starting_state, first_logged) = start?;
    let actions: Vec<LoggedAction> = stored(&bot.log[first_logged..].to_vec());
    let log = GameLog {
        starting_state,
        actions,
    };
    Some(replay(&log).is_ok_and(|rebuilt| as_json(&rebuilt) == as_json(&state)))
}

/// Run with `cargo test --release -- --ignored toolbox_matchups_replay --nocapture`.
#[test]
#[ignore = "replays 135 games; run in release"]
fn the_toolbox_matchups_replay_from_the_starting_state_and_log() {
    let mut games = 0;
    let mut replayed = 0;
    for seed_offset in 0..REPLAY_SEEDS_PER_MATCHUP {
        let seed = FIRST_SEED + seed_offset;
        for (index, matchup) in TOOLBOX_MATCHUPS.iter().enumerate() {
            let style = STYLES[(seed_offset as usize + index) % STYLES.len()];
            games += 1;
            match replay_game(*matchup, style, seed) {
                Some(true) => replayed += 1,
                Some(false) => panic!("{matchup:?} seed {seed} rebuilt a different state"),
                None => {}
            }
        }
    }
    println!("{replayed} of {games} games replayed");
    assert!(
        replayed * REPLAYED_SHARE_DENOMINATOR >= games * REPLAYED_SHARE_NUMERATOR,
        "only {replayed} of {games} replayed"
    );
}

#[test]
fn toolbox_matchups_cover_each_other_deck_from_both_seats_and_the_mirror() {
    let first_seat = TOOLBOX_MATCHUPS
        .iter()
        .filter(|matchup| matchup.first == Deck::ChordToolbox)
        .count();
    assert_eq!(TOOLBOX_MATCHUPS.len(), 2 * OTHER_DECKS + 1);
    assert_eq!(first_seat, OTHER_DECKS + 1);
}
