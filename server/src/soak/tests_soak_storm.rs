use std::panic::{catch_unwind, AssertUnwindSafe};

use serde_json::Value;

use super::env;
use super::summary::{print_anomaly_seeds, print_capped_seeds};
use super::{new_lobby, soak_matchups, Bot, Lobby, Matchup, Style, STORM_MATCHUPS, TURN_CAP};
use crate::game::state::{GameState, GameStatus};
use crate::store::action::LoggedAction;
use crate::store::replay::{has_started, replay, GameLog};

/// Seeds per matchup in the ignored soak: 3400 games in all.
const SEEDS_PER_MATCHUP: u64 = 200;
const FIRST_SEED: u64 = 1;
/// The seed of the three sample games.
const SAMPLE_SEED: u64 = 19;
/// A storm count above 5 means the storm spell was at least the seventh
/// spell of the turn.
const STORM_COUNT_THRESHOLD: u32 = 5;
const REPLAY_SEEDS_PER_MATCHUP: u64 = 5;
const MAX_STEPS: u32 = 100_000;

/// Run with `cargo test --release -- --ignored soak_storm --nocapture`.
#[test]
#[ignore = "plays 3400 games; run in release"]
fn soak_storm_matchups_play_cleanly() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, reports) = soak_matchups(&STORM_MATCHUPS, first, seeds, env::styles());
    println!("{summary}");
    print_capped_seeds(&reports);
    print_anomaly_seeds(&reports);
    let over_five = reports
        .iter()
        .filter(|report| report.max_storm_count > STORM_COUNT_THRESHOLD)
        .count();
    println!(
        "storm counts above {STORM_COUNT_THRESHOLD}: {over_five} of {} games",
        reports.len()
    );
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

/// Three games: Storm against Dimir in each seat, then the mirror.
#[test]
fn soak_storm_sample_plays_every_matchup_cleanly() {
    let sample = super::newest_deck_sample(&STORM_MATCHUPS);
    let (summary, reports) = soak_matchups(sample, SAMPLE_SEED, 1, env::styles());
    println!("{summary}");
    print_capped_seeds(&reports);
    print_anomaly_seeds(&reports);
    assert_eq!(summary.failure_count(), 0, "{summary}");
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

/// Run with `cargo test --release -- --ignored replay_storm --nocapture`.
#[test]
#[ignore = "replays 85 games; run in release"]
fn the_storm_matchups_replay_from_the_starting_state_and_log() {
    let mut games = 0;
    let mut replayed = 0;
    for seed_offset in 0..REPLAY_SEEDS_PER_MATCHUP {
        let seed = FIRST_SEED + seed_offset;
        for (index, matchup) in STORM_MATCHUPS.iter().enumerate() {
            let style = [Style::Classic, Style::Extended, Style::Purposeful]
                [(seed_offset as usize + index) % 3];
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
        replayed * 20 >= games * 19,
        "only {replayed} of {games} replayed"
    );
}

#[test]
fn the_bot_sequences_mana_then_setup_before_the_storm_spell() {
    use crate::cards::card_by_name;
    use crate::game::card::CardInstance;

    let mut state = crate::engine::actions::tests_support::main_phase_game();
    let in_hand = |state: &mut crate::game::state::GameState, name: &str| {
        let id = state.new_object_id();
        let definition = card_by_name(name).unwrap().clone();
        state.objects.insert(
            id,
            CardInstance::new(id, crate::engine::actions::tests_support::ALICE, definition),
        );
        state
            .player_zones
            .get_mut(crate::engine::actions::tests_support::ALICE)
            .unwrap()
            .hand
            .insert(id);
        id
    };
    let ritual = in_hand(&mut state, "Pyretic Ritual");
    let medallion = in_hand(&mut state, "Ruby Medallion");
    let grapeshot = in_hand(&mut state, "Grapeshot");

    let order = super::storm::cast_order;
    assert!(order(&state, ritual) < order(&state, medallion));
    assert!(order(&state, medallion) < order(&state, grapeshot));
}

#[test]
fn storm_matchups_cover_each_other_deck_from_both_seats_and_the_mirror() {
    assert_eq!(STORM_MATCHUPS.len(), 17);
    assert_eq!(
        STORM_MATCHUPS
            .iter()
            .filter(|matchup| matchup.first == super::matchup::Deck::RubyStorm)
            .count(),
        9
    );
}
