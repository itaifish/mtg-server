use std::time::{Duration, Instant};

use mtg_bot::bench_env::{bench, BenchOptions};
use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::game::GameSettings;
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::players::BotKind;
use mtg_bot::reward::RewardSettings;
use mtg_engine::soak::{Deck, Matchup};
use mtg_env::EnvConfig;

const SECONDS: f64 = 2.0;
const THREADS: usize = 2;
/// A storm mirror game takes several seconds in a release build and far
/// longer in a test build, while one action takes well under a second.
const ONE_ACTION: Duration = Duration::from_secs(10);
const STORM_MIRROR: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::RubyStorm,
};

#[test]
fn a_cell_stops_at_its_deadline_in_the_middle_of_a_game() {
    let options = BenchOptions {
        seconds: SECONDS,
        threads: THREADS,
        cells: vec![STORM_MIRROR],
        bot: BotKind::Purposeful,
        settings: GameSettings {
            env: EnvConfig::default(),
            search_steps: DEFAULT_MAX_STEPS,
            encoder: GameEncoder::default(),
            reward: RewardSettings::default(),
        },
        first_seed: 0,
        engine_commit: None,
    };
    let started = Instant::now();
    let report = bench(&options).expect("the bench runs");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs_f64(SECONDS) + ONE_ACTION,
        "the cell took {elapsed:?}"
    );
    let cell = &report.cells[0];
    assert!(cell.games_cut_at_deadline <= THREADS as u64, "{cell:?}");
    assert!(cell.slowest_game_seconds <= SECONDS, "{cell:?}");
}
