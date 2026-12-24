use mtg_bots_contract::encode::{canonicalize, encode};
use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_bots_contract::ContractError;
use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::engine::actions::ActionError;
use mtg_engine::game::state::GameState;
use mtg_env::{Env, EnvConfig, EnvFault};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use thiserror::Error;

#[cfg(test)]
use super::follow_trail::FollowTrail;
use super::policy::{PolicyError, SeatPolicy};

/// Mixed into the seat's seed so the policy's sampling draws come from a
/// separate stream.
const SAMPLING_STREAM: u64 = 0x5EA7_D2A3_0000_0001;
/// An action takes a few picks: the card, its targets, its modes and its
/// payment. No listed action takes this many, so reaching it means the
/// environment keeps listing sub-decisions.
const MAX_PICKS_PER_ACTION: usize = 256;

#[derive(Debug, Error)]
pub enum TrainedError {
    #[error(transparent)]
    Fault(#[from] EnvFault),
    #[error("the bot has no seat in the game")]
    NoSeat,
    #[error("action {sequence} of the log does not replay: {source}")]
    Replay {
        sequence: usize,
        source: ActionError,
    },
    #[error("the environment does not wait on the bot")]
    NotToAct,
    #[error("the environment moved the other seat before the bot")]
    OtherSeatFirst,
    #[error("cannot encode the decision: {0}")]
    Encode(#[from] ContractError),
    #[error("the policy failed: {0}")]
    Policy(#[from] PolicyError),
    #[error("the policy chose candidate {chosen} of {listed}")]
    Unlisted { chosen: usize, listed: usize },
    #[error("the action was not complete after {MAX_PICKS_PER_ACTION} picks")]
    TooManyPicks,
}

/// The actions of one decision, and how many times the policy was asked for
/// them. The environment takes a decision with one legal candidate, and a
/// payment its payment macro makes, without the policy, as in training.
#[derive(Debug, Clone)]
pub struct Decided {
    pub actions: Vec<GameAction>,
    pub picks: usize,
}

/// The trained policy's view of one game: the bot environment follows each
/// state of the game's log, as it followed each state in training, and each
/// decision is listed and chosen on a copy of it. The copy also takes the
/// forced decisions of the person's seat, and those never reach the game.
pub struct TrainedSeat {
    env: Env,
    seat: Seat,
    draws: ChaCha8Rng,
    /// The game after the logged actions the seat has followed.
    followed: GameState,
    /// How many logged actions the seat has followed.
    logged: usize,
    #[cfg(test)]
    trail: FollowTrail,
}

impl TrainedSeat {
    /// The seat at the logged start of the game, before its first logged
    /// action.
    pub fn adopt(start: &GameState, bot_id: &str, seed: u64) -> Result<Self, TrainedError> {
        let env = Env::adopt(start, &EnvConfig::default())?;
        let seat = Seat::ALL
            .iter()
            .copied()
            .find(|seat| env.player_id(*seat) == bot_id)
            .ok_or(TrainedError::NoSeat)?;
        Ok(Self {
            env,
            seat,
            draws: ChaCha8Rng::seed_from_u64(seed ^ SAMPLING_STREAM),
            followed: start.clone(),
            logged: 0,
            #[cfg(test)]
            trail: FollowTrail::default(),
        })
    }

    pub fn logged(&self) -> usize {
        self.logged
    }

    pub fn action_count(&self) -> u64 {
        self.followed.action_count
    }

    /// Applies `actions`, the next actions of the log, and follows each
    /// state they lead to.
    pub fn catch_up(&mut self, actions: &[LoggedAction]) -> Result<(), TrainedError> {
        for action in actions {
            action
                .apply(&mut self.followed)
                .map_err(|source| TrainedError::Replay {
                    sequence: self.logged,
                    source,
                })?;
            self.env.follow(&self.followed);
            self.logged += 1;
            #[cfg(test)]
            self.trail.followed.push(self.followed.action_count);
        }
        #[cfg(test)]
        self.trail.reads.push(actions.len());
        Ok(())
    }

    #[cfg(test)]
    pub fn trail(&self) -> &FollowTrail {
        &self.trail
    }

    /// The engine actions of the bot's next decision in the state it
    /// followed last, in order.
    pub fn decide(&mut self, policy: &dyn SeatPolicy) -> Result<Decided, TrainedError> {
        let mut trial = self.env.clone();
        trial.open_decision()?;
        for picks in 0..MAX_PICKS_PER_ACTION {
            if !trial.action_log().is_empty() {
                let actions = self.bot_actions(&trial)?;
                return Ok(Decided { actions, picks });
            }
            if trial.to_act() != Some(self.seat) {
                return Err(TrainedError::NotToAct);
            }
            let view = trial.observe(self.seat);
            let listed = trial.legal(self.seat);
            let mut point = listed.clone();
            canonicalize(&view, &mut point)?;
            let row = encode(&view, &point)?;
            let chosen = policy.choose(&row, self.draws.gen())?;
            let unlisted = TrainedError::Unlisted {
                chosen,
                listed: point.candidates.len(),
            };
            let index = point
                .candidates
                .get(chosen)
                .and_then(|candidate| {
                    listed
                        .candidates
                        .iter()
                        .position(|known| known == candidate)
                })
                .and_then(|index| u16::try_from(index).ok())
                .ok_or(unlisted)?;
            trial.step(self.seat, CandidateIndex(index))?;
        }
        Err(TrainedError::TooManyPicks)
    }

    /// The actions the copy logged for the bot before any action of the
    /// other seat.
    fn bot_actions(&self, trial: &Env) -> Result<Vec<GameAction>, TrainedError> {
        let bot_id = trial.player_id(self.seat);
        let taken: Vec<GameAction> = trial
            .action_log()
            .iter()
            .take_while(|logged| logged.player_id == bot_id)
            .map(|logged| logged.action.action.clone())
            .collect();
        if taken.is_empty() {
            return Err(TrainedError::OtherSeatFirst);
        }
        Ok(taken)
    }
}
