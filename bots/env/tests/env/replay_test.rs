use mtg_engine::replay::{replay, GameLog};
use mtg_env::fuzz::play_random;
use mtg_env::preset_lists;
use mtg_env::EnvConfig;

use crate::corpus::{experiment, games};

/// The action log replays through `mtg_engine::replay` to the same final
/// game, and the same seed plays the same game twice.
#[test]
fn action_log_replays_to_the_final_state() {
    let config = EnvConfig::default();
    for matchup in experiment() {
        for seed in 0..games(1) {
            let (env, result) = play_random(&preset_lists(matchup), seed, &config, |_| {});
            result.expect("the game ends without a fault");
            let env = env.expect("the game starts");
            let log = GameLog {
                starting_state: env.starting_state().clone(),
                actions: env.action_log().to_vec(),
            };
            let replayed = replay(&log).expect("every logged action replays");
            assert_eq!(
                serde_json::to_value(&replayed).expect("the game serializes"),
                serde_json::to_value(env.state()).expect("the game serializes"),
                "{matchup:?} seed {seed}"
            );
        }
    }
}

#[test]
fn a_seed_plays_the_same_game() {
    let config = EnvConfig::default();
    let matchup = experiment()[0];
    let play = || {
        let mut views = vec![];
        let (env, result) = play_random(&preset_lists(matchup), 11, &config, |env| {
            let seat = env.to_act().expect("a seat acts");
            views.push((env.observe(seat), env.legal(seat).clone()));
        });
        (env.map(|env| env.action_log().len()), result, views)
    };
    let (first_log, first_result, first_views) = play();
    let (second_log, second_result, second_views) = play();
    assert_eq!(first_log, second_log);
    assert_eq!(first_result, second_result);
    assert_eq!(first_views, second_views);
}
