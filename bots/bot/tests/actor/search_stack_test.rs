//! A purposeful game, whose cloning search maps every bot action to a path
//! through the decision tree, finishes on a thread with the default stack.
//! A Ruby Storm turn chains rituals, each with mana and target sub-points,
//! so its paths are the longest the presets make.

use std::thread;

use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::game::{Failure, Game, GameSettings, GameSpec, SeatPlan};
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::players::{BotKind, Player};
use mtg_bot::reward::RewardSettings;
use mtg_bot::seeds::episode_id;
use mtg_engine::soak::{Deck, Matchup};
use mtg_env::EnvConfig;

/// The 2 MiB Rust gives a spawned thread when `RUST_MIN_STACK` is unset.
const THREAD_STACK: usize = 2 * 1024 * 1024;
/// A game with a Ruby Storm turn whose path is deep enough that a search
/// keeping one stack frame per sub-point overflows `THREAD_STACK`.
const DEEP_SEED: u64 = 2_000_000_001;
const STORM_MIRROR: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::RubyStorm,
};

fn play(seed: u64) {
    let plan = SeatPlan {
        player: Player::Bot(BotKind::Purposeful),
        record: true,
    };
    let spec = GameSpec {
        matchup: STORM_MIRROR,
        game_seed: seed,
        episode_id: episode_id(0, &[&seed.to_le_bytes()]),
        seats: [plan.clone(), plan],
        scenario: None,
    };
    let settings = GameSettings {
        env: EnvConfig::default(),
        search_steps: DEFAULT_MAX_STEPS,
        encoder: GameEncoder::default(),
        reward: RewardSettings::default(),
    };
    let mut game = Game::new(spec, &settings).expect("the game starts");
    if let Err(error) = game.advance() {
        assert_ne!(error.failure(), Failure::Bug, "seed {seed}: {error}");
    }
}

#[test]
#[ignore = "plays a full storm mirror game; run in release"]
fn a_deep_storm_turn_fits_the_default_thread_stack() {
    thread::Builder::new()
        .stack_size(THREAD_STACK)
        .spawn(|| play(DEEP_SEED))
        .expect("the thread starts")
        .join()
        .expect("the game fits the stack");
}
