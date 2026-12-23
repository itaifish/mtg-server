//! `mtg-bot infer`: a gRPC service that runs the policy network for batches
//! of observation rows from many actors.

pub mod batcher;
pub mod config;
#[cfg(test)]
mod cuda_options_test;
pub mod error;
pub mod fetch;
pub mod loader;
pub mod memory;
#[cfg(test)]
mod memory_test;
pub mod metrics;
pub mod model;
pub mod ort_model;
#[cfg(test)]
mod ort_names_test;
pub mod parity;
pub mod placement;
#[cfg(test)]
mod placement_test;
pub mod proto;
pub mod request;
pub mod rows;
#[cfg(test)]
mod rows_test;
pub mod scoring;
pub mod server;
pub mod sessions;
pub mod watcher;
