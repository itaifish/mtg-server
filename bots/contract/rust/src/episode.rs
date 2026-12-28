//! One seat's trajectory through one game: every decision the policy made,
//! how the game ended, who the opponent was and which checkpoint played. The
//! Arrow columns that repeat these facts on every row are derived from this
//! type in `batch.rs`.

use std::fmt;
use std::str::FromStr;

use crate::constants::EPISODE_ID_BYTES;
use crate::error::ContractError;
use crate::labels::PrivilegedLabels;
use crate::tensors::ObsRow;
use crate::view::CandidateIndex;
use crate::vocab::{DecisionKind, Seat};

const CHECKPOINT_UPDATE_MARKER: &str = "-u";
const CHECKPOINT_UPDATE_DIGITS: usize = 8;
const OPPONENT_SEPARATOR: char = ':';
const BOT_VERSION_SEPARATOR: char = '@';
const CHECKPOINT_OPPONENT: &str = "checkpoint";
const BOT_OPPONENT: &str = "bot";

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

/// Who played the other seat, written as `checkpoint:<checkpoint-id>` or
/// `bot:<name>@<version>`, for example `bot:purposeful@48a5f52`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Opponent {
    Checkpoint(CheckpointId),
    Bot { name: String, version: String },
}

fn is_label(text: &str) -> bool {
    !text.is_empty()
        && text.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_' || byte == b'.'
        })
}

impl Opponent {
    pub fn bot(name: impl Into<String>, version: impl Into<String>) -> Result<Self, ContractError> {
        let (name, version) = (name.into(), version.into());
        if !is_label(&name) || !is_label(&version) {
            return Err(ContractError::BadOpponent {
                opponent: format!(
                    "{BOT_OPPONENT}{OPPONENT_SEPARATOR}{name}{BOT_VERSION_SEPARATOR}{version}"
                ),
            });
        }
        Ok(Self::Bot { name, version })
    }
}

impl fmt::Display for Opponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Checkpoint(checkpoint) => {
                write!(f, "{CHECKPOINT_OPPONENT}{OPPONENT_SEPARATOR}{checkpoint}")
            }
            Self::Bot { name, version } => write!(
                f,
                "{BOT_OPPONENT}{OPPONENT_SEPARATOR}{name}{BOT_VERSION_SEPARATOR}{version}"
            ),
        }
    }
}

impl FromStr for Opponent {
    type Err = ContractError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || ContractError::BadOpponent {
            opponent: text.to_owned(),
        };
        let (kind, value) = text.split_once(OPPONENT_SEPARATOR).ok_or_else(bad)?;
        match kind {
            CHECKPOINT_OPPONENT => value.parse().map(Self::Checkpoint).map_err(|_| bad()),
            BOT_OPPONENT => {
                let (name, version) = value.split_once(BOT_VERSION_SEPARATOR).ok_or_else(bad)?;
                Self::bot(name, version).map_err(|_| bad())
            }
            _ => Err(bad()),
        }
    }
}

/// A seat's reward for a game the rules ended. The value head ends in a
/// tanh, so a reward outside `[-1, 1]` is a target the network cannot reach.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reward(f32);

impl Reward {
    pub const MIN: f32 = -1.0;
    pub const MAX: f32 = 1.0;
    /// The rewards of a game scored by its result alone.
    pub const WIN: Self = Self(Self::MAX);
    pub const LOSS: Self = Self(Self::MIN);
    pub const DRAW: Self = Self(0.0);

    pub fn new(value: f32) -> Result<Self, ContractError> {
        if (Self::MIN..=Self::MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(ContractError::RewardRange { reward: value })
        }
    }

    pub fn value(self) -> f32 {
        self.0
    }

    /// The reward of the other seat. The game is zero-sum.
    pub fn opponent(self) -> Self {
        Self(-self.0)
    }
}

/// How the game ended. Both ends are terminal for value targets: the turn
/// cap is a draw with reward 0, and the learner never bootstraps past it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EpisodeEnd {
    /// The rules ended the game, and the seat of the episode got this reward.
    Terminal(Reward),
    /// The game reached `TURN_CAP` turns.
    TurnCap,
}

impl EpisodeEnd {
    pub fn reward(self) -> f32 {
        match self {
            Self::Terminal(reward) => reward.value(),
            Self::TurnCap => Reward::DRAW.value(),
        }
    }

    pub fn from_flags(reward: f32, terminal: bool, turn_cap: bool) -> Result<Self, ContractError> {
        let bad = ContractError::BadEnd {
            reward,
            terminal,
            turn_cap,
        };
        match (terminal, turn_cap) {
            (true, false) => Reward::new(reward).map(Self::Terminal).map_err(|_| bad),
            (false, true) if reward == Reward::DRAW.value() => Ok(Self::TurnCap),
            _ => Err(bad),
        }
    }
}

/// One non-forced decision: the observation and the chosen candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// The decision's position among every decision of the game, both seats
    /// and forced decisions included, from 0. It is the counter of the
    /// policy sampling stream.
    game_step: u32,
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
        game_step: u32,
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
            game_step,
            turn,
            kind,
            obs,
            action,
        })
    }

    pub fn game_step(&self) -> u32 {
        self.game_step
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
    /// probability, no checkpoint and no policy version.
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
    /// The engine's `GameState` seed. The engine draws the shuffles and
    /// every in-game random choice from this one stream.
    pub game_seed: u64,
    /// The key of the policy sampling stream, see `sampling::policy_uniform`.
    pub policy_seed: u64,
    pub seat: Seat,
    pub labels: PrivilegedLabels,
    pub opponent: Opponent,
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
        let game_steps: Vec<u32> = steps.decisions().map(Decision::game_step).collect();
        if let Some(position) = game_steps.windows(2).position(|pair| pair[0] >= pair[1]) {
            return Err(ContractError::GameStepOrder { row: position + 1 });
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

    /// `None` for behavior-cloning data.
    pub fn policy_version(&self) -> Option<u64> {
        self.steps.checkpoint().map(CheckpointId::policy_version)
    }
}
