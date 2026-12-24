//! The seat the server plays when a person starts a game against the
//! trained bot.
//!
//! - `SeatPolicy` is the interface to the trained policy. `ort_policy` runs
//!   the network on ONNX Runtime when the `trained-bot` feature is on.
//! - `TrainedSeat` has the bot environment follow the game and lists each
//!   decision as the policy saw it in training.
//! - `Fallback` is the purposeful bot of the soak tests. It plays a decision
//!   the policy cannot.
//! - `BotSeat` puts these together for one game, and `BotDrivers` runs the
//!   seats against the store.

mod availability;
mod commit;
mod driver;
mod fallback;
#[cfg(test)]
mod follow_trail;
#[cfg(feature = "trained-bot")]
mod ort_policy;
mod policy;
#[cfg(any(test, feature = "trained-bot"))]
mod probe;
mod seat;
mod slots;
mod trained;

pub use availability::{BotOpponent, LoadPolicy, BOT_PLAYER_NAME, BOT_POLICY_PATH_ENV_VAR};
pub use driver::{BotDrivers, BotGame};

/// How this build loads the trained policy.
#[cfg(feature = "trained-bot")]
pub const POLICY_LOADER: Option<LoadPolicy> = Some(ort_policy::load_policy);
/// This build cannot load the trained policy.
#[cfg(not(feature = "trained-bot"))]
pub const POLICY_LOADER: Option<LoadPolicy> = None;

#[cfg(test)]
mod tests_availability;
#[cfg(test)]
mod tests_driver_bot_game;
#[cfg(test)]
mod tests_driver_catch_up_postgres;
#[cfg(test)]
mod tests_driver_claim;
#[cfg(test)]
mod tests_driver_finished_kick;
#[cfg(test)]
mod tests_driver_id_postgres;
#[cfg(test)]
mod tests_driver_kick_limit_postgres;
#[cfg(test)]
mod tests_driver_lease_expiry_postgres;
#[cfg(test)]
mod tests_driver_lease_keeps_seat_postgres;
#[cfg(test)]
mod tests_driver_lease_postgres;
#[cfg(test)]
mod tests_driver_limit_postgres;
#[cfg(test)]
mod tests_driver_no_wait_postgres;
#[cfg(test)]
mod tests_driver_panic_postgres;
#[cfg(test)]
mod tests_driver_postgres;
#[cfg(test)]
mod tests_driver_room;
#[cfg(test)]
mod tests_driver_time_loss_postgres;
#[cfg(all(test, feature = "trained-bot"))]
mod tests_ort_policy;
#[cfg(test)]
mod tests_probe;
#[cfg(test)]
mod tests_seat;
#[cfg(test)]
mod tests_seat_follow;
#[cfg(test)]
mod tests_seat_no_policy;
#[cfg(test)]
mod tests_slots;
#[cfg(test)]
pub(crate) mod tests_support;
#[cfg(test)]
mod tests_support_postgres;
