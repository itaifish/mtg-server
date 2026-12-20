//! The bot training environment over the `mtg-engine` rules engine. One
//! `Env` plays one game. It shows each seat only what that seat can see
//! (`observe`), lists the exact legal choices of the current decision as a
//! `DecisionPoint` of the `mtg-bots-contract` crate (`legal`), and applies a
//! choice (`step`). A decision with one legal choice, and a mana payment the
//! payment macro can make, never reach the policy.
//!
//! A game starts from two explicit lists (`Env::new` takes two `SeatList`s,
//! and `preset_lists` turns a preset matchup into them). The list rules:
//! 1. Each list must be a legal Modern deck with at most `LIST_MAX_TOKENS`
//!    distinct entries, or the game never starts (`EnvFault::IllegalList`).
//! 2. Before the first mulligan the environment records every object the
//!    lobby loaded, with the card it was printed as and its starting section.
//! 3. Every view carries the seat's deck tokens, tallied from those records:
//!    a main deck copy is seen while the seat sees it outside the library, a
//!    sideboard copy is accounted for once it leaves the sideboard.
//! 4. Revealed cards of the opponent count printed cards only. Tokens, spell
//!    copies and permanents that copy another card never add to them.

pub mod config;
pub mod env;
pub mod fault;
mod forced;
pub mod fuzz;
mod handles;
mod lists;
mod oracle;
mod payment_macro;
pub mod presets;
mod seats;
mod tree;
mod view;

pub use config::{EnvConfig, MACRO_VERSION, POLICY_STREAM, TURN_CAP};
pub use env::{DecisionCounts, Env, FaceDownZone, Outcome, Rewritten, StepOutcome};
pub use fault::{EnvFault, FaultContext};
pub use mtg_bots_contract::view::{CandidateIndex, DecisionPoint, PublicView};
pub use mtg_bots_contract::vocab::Seat;
pub use mtg_engine::soak::{Deck, Matchup, SeatList, DECK_NAMES};
pub use presets::preset_lists;
