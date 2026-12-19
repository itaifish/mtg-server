//! The rules engine: game state, cards, decks, the actions players take, the
//! replay of an action log and the seeded soak bot.

pub mod action;
pub mod cards;
pub mod deck;
pub mod engine;
pub mod game;
pub mod replay;
#[cfg(any(test, feature = "soak"))]
pub mod soak;

#[cfg(test)]
mod tests_action_priority;
#[cfg(test)]
mod tests_action_version;
#[cfg(test)]
mod tests_replay;
#[cfg(test)]
mod tests_replay_soak;
