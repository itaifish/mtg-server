//! The reward of a recorded seat. It is paid once, on the last row, and the
//! two seats' rewards sum to zero.
//!
//! The winner gets `base + speed + life` and the loser the negative:
//! 1. `speed` is `speed_bonus` for a win on the winner's turn
//!    `FASTEST_TURN` or earlier. It falls linearly to 0 at the winner's turn
//!    `SLOWEST_TURN`.
//! 2. `life` is `life_bonus` times the winner's life lead over
//!    `STARTING_LIFE`, between 0 and 1. A loser below 0 life counts as 0.
//! 3. `base` is `1 - speed_bonus - life_bonus`, so the largest reward is 1.
//!
//! With both bonuses 0 a win is worth 1 and a loss -1.

use mtg_bots_contract::episode::{EpisodeEnd, Reward};
use mtg_bots_contract::vocab::Seat;
use mtg_env::Outcome;
use thiserror::Error;

use crate::turns::seat_turn;

/// The bonuses of an actor that is given none.
pub mod defaults {
    pub const SPEED_BONUS: f32 = 0.0;
    pub const LIFE_BONUS: f32 = 0.0;
}

/// A win on this turn of the winner, or an earlier one, earns the whole
/// speed bonus.
pub const FASTEST_TURN: u32 = 2;
/// A win on this turn of the winner, or a later one, earns no speed bonus.
pub const SLOWEST_TURN: u32 = 8;
/// CR 103.4: each player starts at 20 life.
pub const STARTING_LIFE: i32 = 20;
const WIN_REWARD: f32 = Reward::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum RewardError {
    #[error("the {name} bonus is {value}, and a bonus is a number from 0 up")]
    Negative { name: &'static str, value: f32 },
    #[error(
        "the speed bonus {speed_bonus} and the life bonus {life_bonus} leave a win no reward above 0"
    )]
    NoBase { speed_bonus: f32, life_bonus: f32 },
}

/// The life totals when the game ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinalLife {
    /// Indexed by `Seat::index`.
    pub life: [i32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RewardSettings {
    speed_bonus: f32,
    life_bonus: f32,
}

impl Default for RewardSettings {
    fn default() -> Self {
        Self {
            speed_bonus: defaults::SPEED_BONUS,
            life_bonus: defaults::LIFE_BONUS,
        }
    }
}

const SPEED_NAME: &str = "speed";
const LIFE_NAME: &str = "life";

/// 1 at `FASTEST_TURN` and earlier, 0 at `SLOWEST_TURN` and later.
fn speed_share(winner_turn: u32) -> f32 {
    let turn = winner_turn.clamp(FASTEST_TURN, SLOWEST_TURN);
    (SLOWEST_TURN - turn) as f32 / (SLOWEST_TURN - FASTEST_TURN) as f32
}

fn life_share(winner_life: i32, loser_life: i32) -> f32 {
    let lead = winner_life.saturating_sub(loser_life.max(0));
    (lead as f32 / STARTING_LIFE as f32).clamp(0.0, 1.0)
}

impl RewardSettings {
    /// Both bonuses must be 0 or more, and must leave a win a reward above
    /// 0, so a win always scores above a draw.
    pub fn new(speed_bonus: f32, life_bonus: f32) -> Result<Self, RewardError> {
        for (name, value) in [(SPEED_NAME, speed_bonus), (LIFE_NAME, life_bonus)] {
            if value.is_nan() || value < 0.0 {
                return Err(RewardError::Negative { name, value });
            }
        }
        if speed_bonus + life_bonus >= WIN_REWARD {
            return Err(RewardError::NoBase {
                speed_bonus,
                life_bonus,
            });
        }
        Ok(Self {
            speed_bonus,
            life_bonus,
        })
    }

    pub fn speed_bonus(&self) -> f32 {
        self.speed_bonus
    }

    pub fn life_bonus(&self) -> f32 {
        self.life_bonus
    }

    /// The reward of `winner` for a win on game turn `game_turn`. Each bonus
    /// is taken off the largest reward by the share the win did not earn,
    /// which equals `base + speed + life` and is exactly 1 for a win that
    /// earns both in full.
    pub fn winner(&self, winner: Seat, game_turn: u32, life: FinalLife) -> Reward {
        let speed = speed_share(seat_turn(winner, game_turn));
        let lead = life_share(
            life.life[winner.index()],
            life.life[winner.opponent().index()],
        );
        let missed = self.speed_bonus * (1.0 - speed) + self.life_bonus * (1.0 - lead);
        Reward::new(WIN_REWARD - missed).expect("the bonuses leave a win a reward in (0, 1]")
    }

    /// How the game ended for `seat`.
    pub fn end(&self, outcome: &Outcome, life: FinalLife, seat: Seat) -> EpisodeEnd {
        match outcome.winner {
            Some(winner) => {
                let reward = self.winner(winner, outcome.turns, life);
                EpisodeEnd::Terminal(if winner == seat {
                    reward
                } else {
                    reward.opponent()
                })
            }
            None if outcome.turn_cap => EpisodeEnd::TurnCap,
            None => EpisodeEnd::Terminal(Reward::DRAW),
        }
    }
}
