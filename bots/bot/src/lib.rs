//! The mtg-server bot binary's library: the actors that play self-play,
//! behavior-cloning and probe games, the inference service they call, the
//! evaluation games, the parity gate and the environment benchmark.

pub mod actor;
pub mod bench_env;
pub mod bench_infer;
pub mod catalog;
pub mod clock;
pub mod cloning;
pub mod decks;
pub mod eval;
pub mod game;
pub mod game_encoder;
pub mod golden;
pub mod infer;
pub mod metrics;
pub mod parity_check;
pub mod players;
pub mod policy;
pub mod reward;
pub mod scenario;
pub mod schedule;
pub mod seeds;
pub mod served_catalog;
pub mod shard;
pub mod spot;
pub mod store;
pub mod table;
pub mod throttle;
pub mod turns;
