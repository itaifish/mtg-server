//! `mtg-bot infer`: a gRPC service that runs the policy network for batches
//! of observation rows from many actors.

pub mod batcher;
pub mod config;
pub mod error;
pub mod loader;
pub mod metrics;
pub mod model;
pub mod ort_model;
pub mod parity;
pub mod proto;
pub mod request;
pub mod scoring;
pub mod server;
pub mod sessions;
pub mod watcher;
