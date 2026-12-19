//! The bot training environment over the `mtg-engine` rules engine. One
//! `Env` plays one game. It shows each seat only what that seat can see
//! (`observe`), lists the exact legal choices of the current decision as a
//! `DecisionPoint` of the `mtg-bots-contract` crate (`legal`), and applies a
//! choice (`step`). A decision with one legal choice, and a mana payment the
//! payment macro can make, never reach the policy.

pub mod config;
pub mod env;
pub mod fault;
mod forced;
pub mod fuzz;
mod handles;
mod oracle;
mod payment_macro;
mod seats;
mod tree;
mod view;

pub use config::{EnvConfig, MACRO_VERSION, POLICY_STREAM, TURN_CAP};
pub use env::{DecisionCounts, Env, Outcome, StepOutcome};
pub use fault::{EnvFault, FaultContext};
pub use mtg_bots_contract::view::{CandidateIndex, DecisionPoint, PublicView};
pub use mtg_bots_contract::vocab::Seat;
pub use mtg_engine::soak::{Deck, Matchup, DECK_NAMES};
