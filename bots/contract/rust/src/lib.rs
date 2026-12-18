//! The contract between the mtg-server bot components: the plain-data view
//! the environment produces, the encoded observation rows, the trajectory
//! schema the actors write and the learner reads, and the card and deck id
//! tables. `schema.json` and `encoder.md` in the parent directory are the
//! source of every constant here.

pub mod constants;
pub mod episode;
pub mod error;
pub mod ids;
pub mod sampling;
pub mod spec;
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
pub mod schema;
#[cfg(feature = "arrow")]
pub mod shard;

pub use constants::*;
pub use error::ContractError;
