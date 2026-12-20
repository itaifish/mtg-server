//! The contract between the mtg-server bot components: the plain-data view
//! the environment produces, the reference encoder, the encoded observation
//! rows, the trajectory schema the actors write and the learner reads, the
//! ONNX input collate, the card and deck id tables and the card feature
//! table. `schema.json` and
//! `encoder.md` in the parent directory are the source of every constant
//! here.

pub mod collate;
pub mod constants;
pub mod encode;
pub mod episode;
pub mod error;
pub mod features;
pub mod handles;
pub mod ids;
pub mod labels;
pub mod lists;
pub mod modules;
pub mod parity;
pub mod parts;
pub mod prefix_hash;
pub mod sampling;
pub mod spec;
pub mod stamp;
pub mod tensors;
pub mod view;
pub mod vocab;

#[cfg(feature = "arrow")]
pub mod batch;
#[cfg(feature = "arrow")]
mod columns;
#[cfg(feature = "arrow")]
pub mod metadata;
#[cfg(feature = "arrow")]
pub mod observations;
#[cfg(feature = "arrow")]
pub mod schema;
#[cfg(feature = "arrow")]
pub mod shard;

pub use constants::*;
pub use error::ContractError;
