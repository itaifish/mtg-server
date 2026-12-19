//! The observation encoder for the mtg-server bots. It turns the
//! `PublicView` and `DecisionPoint` the environment shows a seat into the
//! observation row the policy reads, and collects a seat's decisions into
//! the Arrow episode batches the actors write to shards.
//!
//! The encoding itself is the reference encoder in `mtg-bots-contract`,
//! which `bots/contract/encoder.md` specifies and `ENCODER_VERSION` names.
//! `synthetic` generates observations for the encoder's tests until the
//! environment's fuzz corpus exists.

pub mod batch;
pub mod digest;
pub mod encoder;
pub mod episode;
pub mod error;
pub mod histogram;
pub mod synthetic;
pub mod tokens;

pub use batch::episode_batch;
pub use digest::{row_bytes, row_sha256};
pub use encoder::{EncodedDecision, ObservationEncoder, ReferenceEncoder};
pub use episode::{Behavior, Checkpoint, Cloned, EpisodeWriter};
pub use error::EncodeError;
pub use histogram::Histogram;
pub use mtg_bots_contract::ENCODER_VERSION;
pub use tokens::TokenCensus;
