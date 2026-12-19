//! Behavior cloning: the purposeful bot's actions as paths through the
//! environment's decision tree, so each sub-point becomes a cloning row.

pub mod search;
pub mod signature;

pub use search::{path_for, Path, Unmappable, DEFAULT_MAX_STEPS};
