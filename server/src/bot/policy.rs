use mtg_bots_contract::tensors::ObsRow;
use thiserror::Error;

/// Why a policy has no choice for a decision.
#[derive(Debug, Error)]
#[error("{0}")]
pub struct PolicyError(pub String);

/// What chooses the bot's actions. The bot seat depends on this trait, so a
/// test plays a game with no network.
pub trait SeatPolicy: Send + Sync {
    /// The position of the chosen candidate in `row.candidates()`. `uniform`
    /// is a draw from the range 0 to 1, for a policy that samples.
    fn choose(&self, row: &ObsRow, uniform: f64) -> Result<usize, PolicyError>;
}
