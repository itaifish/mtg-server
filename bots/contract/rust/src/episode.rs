//! One seat's trajectory through one game: every decision the policy made,
//! how the game ended and which checkpoint played it. The Arrow columns that
//! repeat these facts on every row are derived from this type in `ipc.rs`.

use std::fmt;
use std::str::FromStr;

use crate::constants::EPISODE_ID_BYTES;
use crate::error::ContractError;
use crate::ids::DeckId;
use crate::tensors::ObsRow;
use crate::view::CandidateIndex;
use crate::vocab::{DecisionKind, Seat};

const CHECKPOINT_UPDATE_MARKER: &str = "-u";
const CHECKPOINT_UPDATE_DIGITS: usize = 8;

/// A UUIDv7, shared by both seats of a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EpisodeId(pub [u8; EPISODE_ID_BYTES]);

/// `<run-id>-u<update>`, with the update zero-padded to 8 digits. The update
/// number is the checkpoint's `policy_version`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CheckpointId {
    run_id: String,
    update: u64,
}

impl CheckpointId {
    pub fn new(run_id: impl Into<String>, update: u64) -> Result<Self, ContractError> {
        let run_id = run_id.into();
        if run_id.is_empty() {
            return Err(ContractError::BadCheckpointId {
                id: format!("{CHECKPOINT_UPDATE_MARKER}{update}"),
            });
        }
        Ok(Self { run_id, update })
    }

    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    pub fn policy_version(&self) -> u64 {
        self.update
    }
}

impl fmt::Display for CheckpointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{CHECKPOINT_UPDATE_MARKER}{:0width$}",
            self.run_id,
            self.update,
            width = CHECKPOINT_UPDATE_DIGITS
        )
    }
}

impl FromStr for CheckpointId {
    type Err = ContractError;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        let bad = || ContractError::BadCheckpointId { id: id.to_owned() };
        let (run_id, digits) = id.rsplit_once(CHECKPOINT_UPDATE_MARKER).ok_or_else(bad)?;
        if digits.len() < CHECKPOINT_UPDATE_DIGITS
            || !digits.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(bad());
        }
        let checkpoint = Self::new(run_id, digits.parse().map_err(|_| bad())?)?;
        if checkpoint.to_string() != id {
            return Err(bad());
        }
        Ok(checkpoint)
    }
}

/// The result of a game that the rules ended, for the seat of the episode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Loss,
    Draw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpisodeEnd {
    Terminal(Outcome),
    /// The game reached the turn cap. It scores as a draw.
    Truncated,
}

impl EpisodeEnd {
    pub const WIN_REWARD: f32 = 1.0;
    pub const LOSS_REWARD: f32 = -1.0;
    pub const DRAW_REWARD: f32 = 0.0;

    pub fn reward(self) -> f32 {
        match self {
            Self::Terminal(Outcome::Win) => Self::WIN_REWARD,
            Self::Terminal(Outcome::Loss) => Self::LOSS_REWARD,
            Self::Terminal(Outcome::Draw) | Self::Truncated => Self::DRAW_REWARD,
        }
    }

    pub fn from_flags(reward: f32, terminal: bool, truncated: bool) -> Result<Self, ContractError> {
        let end = match (terminal, truncated) {
            (true, false) if reward == Self::WIN_REWARD => Self::Terminal(Outcome::Win),
            (true, false) if reward == Self::LOSS_REWARD => Self::Terminal(Outcome::Loss),
            (true, false) if reward == Self::DRAW_REWARD => Self::Terminal(Outcome::Draw),
            (false, true) if reward == Self::DRAW_REWARD => Self::Truncated,
            _ => {
                return Err(ContractError::BadEnd {
                    reward,
                    terminal,
                    truncated,
                })
            }
        };
        Ok(end)
    }
}

/// One non-forced decision: the observation and the chosen candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    turn: u16,
    kind: DecisionKind,
    obs: ObsRow,
    action: CandidateIndex,
}

impl Decision {
    /// A forced decision has one candidate, and the environment applies it
    /// without the policy, so a trajectory decision has at least two.
    pub const MIN_CANDIDATES: usize = 2;

    pub fn new(
        turn: u16,
        kind: DecisionKind,
        obs: ObsRow,
        action: CandidateIndex,
    ) -> Result<Self, ContractError> {
        let candidates = obs.candidates().len();
        if candidates < Self::MIN_CANDIDATES {
            return Err(ContractError::ForcedDecision);
        }
        if usize::from(action.0) >= candidates {
            return Err(ContractError::ActionOutOfRange {
                action: action.0,
                candidates,
            });
        }
        Ok(Self {
            turn,
            kind,
            obs,
            action,
        })
    }

    pub fn turn(&self) -> u16 {
        self.turn
    }

    pub fn kind(&self) -> DecisionKind {
        self.kind
    }

    pub fn obs(&self) -> &ObsRow {
        &self.obs
    }

    pub fn action(&self) -> CandidateIndex {
        self.action
    }
}

/// A decision the network made, with the behavior log-probability of the
/// chosen action and the value estimate the network gave.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyStep {
    pub decision: Decision,
    pub logp: f32,
    /// A diagnostic only. The learner never trains on it.
    pub value: Option<f32>,
}

/// Who chose the actions of an episode.
#[derive(Debug, Clone, PartialEq)]
pub enum Steps {
    /// The purposeful bot, for behavior cloning. There is no behavior
    /// probability and no checkpoint.
    Cloned(Vec<Decision>),
    Policy {
        checkpoint: CheckpointId,
        steps: Vec<PolicyStep>,
    },
}

impl Steps {
    pub fn len(&self) -> usize {
        match self {
            Self::Cloned(decisions) => decisions.len(),
            Self::Policy { steps, .. } => steps.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn decisions(&self) -> Box<dyn Iterator<Item = &Decision> + '_> {
        match self {
            Self::Cloned(decisions) => Box::new(decisions.iter()),
            Self::Policy { steps, .. } => Box::new(steps.iter().map(|step| &step.decision)),
        }
    }

    pub fn checkpoint(&self) -> Option<&CheckpointId> {
        match self {
            Self::Cloned(_) => None,
            Self::Policy { checkpoint, .. } => Some(checkpoint),
        }
    }
}

/// The facts about a game that every episode of that game shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodeGame {
    pub id: EpisodeId,
    pub seed: u64,
    pub seat: Seat,
    pub deck: DeckId,
    pub opponent_deck: DeckId,
    /// `None` when the opponent is not a checkpoint, such as the purposeful
    /// bot.
    pub opponent_checkpoint: Option<CheckpointId>,
}

/// One seat's complete trajectory through one game, with at least one
/// decision.
#[derive(Debug, Clone, PartialEq)]
pub struct Episode {
    game: EpisodeGame,
    steps: Steps,
    end: EpisodeEnd,
}

impl Episode {
    pub fn new(game: EpisodeGame, steps: Steps, end: EpisodeEnd) -> Result<Self, ContractError> {
        if steps.is_empty() {
            return Err(ContractError::EmptyEpisode);
        }
        if let Some(decision) = steps
            .decisions()
            .find(|decision| decision.obs().deck() != game.deck)
        {
            return Err(ContractError::DeckMismatch {
                episode: game.deck.0,
                row: decision.obs().deck().0,
            });
        }
        Ok(Self { game, steps, end })
    }

    pub fn game(&self) -> &EpisodeGame {
        &self.game
    }

    pub fn steps(&self) -> &Steps {
        &self.steps
    }

    pub fn end(&self) -> EpisodeEnd {
        self.end
    }

    pub fn policy_version(&self) -> u64 {
        self.steps
            .checkpoint()
            .map_or(0, CheckpointId::policy_version)
    }
}
