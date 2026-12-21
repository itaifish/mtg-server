//! One game between two seat players, played until a network seat has to
//! decide. The actor collects those decisions across its games and answers
//! them in batches, so a game here never calls a network itself.

use std::iter::once;
use std::time::Instant;

use mtg_bots_contract::episode::{
    CheckpointId, Episode, EpisodeEnd, EpisodeGame, EpisodeId, Outcome as SeatOutcome,
};
use mtg_bots_contract::labels::PrivilegedLabels;
use mtg_bots_contract::sampling::policy_uniform;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::Seat;
use mtg_encode::{Checkpoint, Cloned, EncodeError, EncodedDecision, EpisodeWriter};
use mtg_engine::action::LoggedAction;
use mtg_env::{preset_lists, Env, EnvConfig, EnvFault, Matchup, Outcome};
use thiserror::Error;

use crate::decks::{labels, UnknownDeck};
use crate::game_encoder::GameEncoder;
use crate::players::{BotKind, Player};
use crate::policy::random::random_choice;
use crate::policy::soak::{BotError, PurposefulBot};
use crate::policy::{Act, RowOutcome};

/// Who plays a seat and whether its decisions go into a shard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatPlan {
    pub player: Player,
    pub record: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameSpec {
    pub matchup: Matchup,
    pub game_seed: u64,
    pub episode_id: EpisodeId,
    /// Indexed by `Seat::index`.
    pub seats: [SeatPlan; 2],
}

impl GameSpec {
    pub fn seat(&self, seat: Seat) -> &SeatPlan {
        &self.seats[seat.index()]
    }
}

#[derive(Debug, Clone)]
pub struct GameSettings {
    pub env: EnvConfig,
    /// The step budget of one behavior-cloning path search.
    pub search_steps: usize,
    pub encoder: GameEncoder,
}

#[derive(Debug, Error)]
pub enum GameError {
    #[error(transparent)]
    Fault(#[from] EnvFault),
    #[error(transparent)]
    Encode(#[from] EncodeError),
    #[error(transparent)]
    Bot(#[from] BotError),
    #[error("the inference service refused a row: {0}")]
    Refusal(String),
    #[error("the network chose candidate {action} of {candidates}")]
    BadAction { action: u16, candidates: usize },
    #[error("the encoder's candidates differ from the ones the environment listed")]
    Unlisted,
    #[error(transparent)]
    Deck(#[from] UnknownDeck),
}

/// Why a game was given up, for the actor's counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Failure {
    EnvFault,
    EncoderOverflow,
    BcUnmappable,
    BotFailure,
    Refusal,
    Bug,
}

impl GameError {
    pub fn failure(&self) -> Failure {
        match self {
            Self::Fault(EnvFault::Encode { overflow: true, .. }) => Failure::EncoderOverflow,
            Self::Fault(EnvFault::Encode { .. }) => Failure::Bug,
            Self::Fault(_) => Failure::EnvFault,
            Self::Encode(error) if error.is_overflow() => Failure::EncoderOverflow,
            Self::Bot(BotError::Unmappable(_)) => Failure::BcUnmappable,
            Self::Bot(BotError::Failed(_)) => Failure::BotFailure,
            Self::Refusal(_) => Failure::Refusal,
            Self::Encode(_) | Self::BadAction { .. } | Self::Unlisted | Self::Deck(_) => {
                Failure::Bug
            }
        }
    }
}

enum Recorder {
    Cloned(EpisodeWriter<Cloned>),
    Network(EpisodeWriter<Checkpoint>),
}

impl Recorder {
    fn finish(self, end: EpisodeEnd) -> Result<Option<Episode>, EncodeError> {
        match self {
            Self::Cloned(writer) => writer.finish(end),
            Self::Network(writer) => writer.finish(end),
        }
    }
}

/// A network decision the game waits on.
struct Waiting {
    seat: Seat,
    decision: EncodedDecision,
    /// The environment's candidate index of each canonical index.
    order: Vec<CandidateIndex>,
    uniform: f64,
}

/// What the actor needs to ask the network.
pub struct Pending<'a> {
    pub checkpoint: &'a CheckpointId,
    pub row: &'a ObsRow,
    pub uniform: f64,
}

/// A game that ended by the rules or at the turn cap.
#[derive(Debug, Clone)]
pub struct FinishedGame {
    pub spec: GameSpec,
    pub outcome: Outcome,
    /// One per recorded seat that made at least one decision.
    pub episodes: Vec<Episode>,
    /// Indexed by `Seat::index`: the seat's non-forced decisions.
    pub decisions: [u32; 2],
    pub actions: Vec<LoggedAction>,
}

impl FinishedGame {
    /// The tokens the encoder's overflow policy dropped over every recorded
    /// decision, for the `EncoderTruncations` metric.
    pub fn dropped_tokens(&self) -> u64 {
        self.episodes
            .iter()
            .flat_map(|episode| episode.steps().decisions())
            .map(|decision| u64::from(decision.obs().dropped_tokens()))
            .sum()
    }
}

/// A game given up part way, including one with a decision that did not
/// encode. Its episodes are dropped, so neither seat learns from a game the
/// encoder could not see whole, and evaluation records it as a fault.
#[derive(Debug, Clone)]
pub struct AbandonedGame {
    pub spec: GameSpec,
    pub failure: Failure,
    pub message: String,
    pub turns: u32,
    /// Indexed by `Seat::index`: the seat's non-forced decisions so far.
    pub decisions: [u32; 2],
}

pub struct Game {
    spec: GameSpec,
    env: Env,
    bot: Option<PurposefulBot>,
    recorders: [Option<Recorder>; 2],
    waiting: Option<Waiting>,
    encoder: GameEncoder,
}

fn encode(
    encoder: &GameEncoder,
    env: &Env,
    seat: Seat,
) -> Result<(EncodedDecision, Vec<CandidateIndex>), GameError> {
    let view = env.observe(seat);
    let listed = env.legal(seat);
    let mut point = listed.clone();
    let decision = EncodedDecision::new(encoder, &view, &mut point, env.game_step())?;
    let order = point
        .candidates
        .iter()
        .map(|candidate| {
            listed
                .candidates
                .iter()
                .position(|known| known == candidate)
                .and_then(|index| u16::try_from(index).ok())
                .map(CandidateIndex)
                .ok_or(GameError::Unlisted)
        })
        .collect::<Result<_, _>>()?;
    Ok((decision, order))
}

fn seat_end(outcome: &Outcome, seat: Seat) -> EpisodeEnd {
    match outcome.winner {
        Some(winner) if winner == seat => EpisodeEnd::Terminal(SeatOutcome::Win),
        Some(_) => EpisodeEnd::Terminal(SeatOutcome::Loss),
        None if outcome.turn_cap => EpisodeEnd::TurnCap,
        None => EpisodeEnd::Terminal(SeatOutcome::Draw),
    }
}

impl Game {
    pub fn new(spec: GameSpec, settings: &GameSettings) -> Result<Self, GameError> {
        let env = Env::new(&preset_lists(spec.matchup), spec.game_seed, &settings.env)?;
        let (first, second) = (spec.matchup.first, spec.matchup.second);
        let seat_labels: [PrivilegedLabels; 2] = [labels(first, second)?, labels(second, first)?];
        let purposeful = spec
            .seats
            .iter()
            .any(|plan| plan.player == Player::Bot(BotKind::Purposeful));
        let bot = purposeful.then(|| PurposefulBot::new(spec.game_seed, settings.search_steps));
        let recorder = |seat: Seat| -> Option<Recorder> {
            let plan = spec.seat(seat);
            if !plan.record {
                return None;
            }
            let game = EpisodeGame {
                id: spec.episode_id,
                game_seed: spec.game_seed,
                policy_seed: env.policy_seed(),
                seat,
                labels: seat_labels[seat.index()],
                opponent: spec.seat(seat.opponent()).player.opponent(),
            };
            match &plan.player {
                Player::Checkpoint(checkpoint) => Some(Recorder::Network(EpisodeWriter::new(
                    game,
                    Checkpoint(checkpoint.clone()),
                ))),
                Player::Bot(BotKind::Purposeful) => {
                    Some(Recorder::Cloned(EpisodeWriter::new(game, Cloned)))
                }
                Player::Bot(BotKind::Random) => None,
            }
        };
        let recorders = [recorder(Seat::Play), recorder(Seat::Draw)];
        Ok(Self {
            spec,
            env,
            bot,
            recorders,
            waiting: None,
            encoder: settings.encoder.clone(),
        })
    }

    pub fn spec(&self) -> &GameSpec {
        &self.spec
    }

    pub fn env(&self) -> &Env {
        &self.env
    }

    /// The network decision the game waits on, if any.
    pub fn pending(&self) -> Option<Pending<'_>> {
        let waiting = self.waiting.as_ref()?;
        let checkpoint = self.spec.seat(waiting.seat).player.checkpoint()?;
        Some(Pending {
            checkpoint,
            row: waiting.decision.row(),
            uniform: waiting.uniform,
        })
    }

    pub fn is_over(&self) -> bool {
        self.waiting.is_none() && self.env.to_act().is_none()
    }

    /// Plays the scripted seats until a network seat has to decide or the
    /// game ends.
    pub fn advance(&mut self) -> Result<(), GameError> {
        self.advance_while(|| true)
    }

    /// Like `advance`, but stops before the next action once `deadline`
    /// has passed. The game is then neither over nor waiting.
    pub fn advance_until(&mut self, deadline: Instant) -> Result<(), GameError> {
        self.advance_while(|| Instant::now() < deadline)
    }

    fn advance_while(&mut self, mut more: impl FnMut() -> bool) -> Result<(), GameError> {
        while self.waiting.is_none() && more() {
            let Some(seat) = self.env.to_act() else {
                return Ok(());
            };
            self.act(seat)?;
        }
        Ok(())
    }

    fn act(&mut self, seat: Seat) -> Result<(), GameError> {
        match self.spec.seat(seat).player.clone() {
            Player::Checkpoint(_) => {
                let (decision, order) = encode(&self.encoder, &self.env, seat)?;
                let uniform = policy_uniform(self.env.policy_seed(), seat, self.env.game_step());
                self.waiting = Some(Waiting {
                    seat,
                    decision,
                    order,
                    uniform,
                });
                Ok(())
            }
            Player::Bot(BotKind::Random) => {
                let choice = random_choice(&self.env, seat);
                self.step(seat, choice)
            }
            Player::Bot(BotKind::Purposeful) => self.play_purposeful(seat),
        }
    }

    fn play_purposeful(&mut self, seat: Seat) -> Result<(), GameError> {
        let bot = self
            .bot
            .as_mut()
            .expect("a game with a purposeful seat holds the bot");
        let path = bot.plan(&self.env, seat)?;
        if let Some(Recorder::Cloned(writer)) = &mut self.recorders[seat.index()] {
            let before = once(&self.env).chain(path.steps.iter().map(|(_, env)| env));
            for ((choice, _), env) in path.steps.iter().zip(before) {
                let (decision, order) = encode(&self.encoder, env, seat)?;
                let canonical = order
                    .iter()
                    .position(|index| index == choice)
                    .and_then(|position| u16::try_from(position).ok())
                    .map(CandidateIndex)
                    .ok_or(GameError::Unlisted)?;
                writer.push(decision, canonical)?;
            }
        }
        if let Some((_, end)) = path.steps.into_iter().next_back() {
            self.env = end;
        }
        Ok(())
    }

    fn step(&mut self, seat: Seat, choice: CandidateIndex) -> Result<(), GameError> {
        self.env.step(seat, choice)?;
        Ok(())
    }

    /// Applies the network's answer to the pending decision. A refused row
    /// gives up the game.
    pub fn resolve(&mut self, outcome: RowOutcome) -> Result<(), GameError> {
        let waiting = self
            .waiting
            .take()
            .expect("resolve is called only for a pending decision");
        let act: Act = outcome.map_err(GameError::Refusal)?;
        let choice = *waiting
            .order
            .get(usize::from(act.action.0))
            .ok_or(GameError::BadAction {
                action: act.action.0,
                candidates: waiting.order.len(),
            })?;
        if let Some(Recorder::Network(writer)) = &mut self.recorders[waiting.seat.index()] {
            writer.push(waiting.decision, act.action, act.logp, Some(act.value))?;
        }
        self.step(waiting.seat, choice)
    }

    /// Gives the game up after `error`.
    pub fn abandon(self, error: &GameError) -> AbandonedGame {
        abandoned(self.spec, &self.env, error)
    }

    /// The game's result and its episodes. Call once `is_over` is true.
    pub fn finish(self) -> Result<FinishedGame, Box<AbandonedGame>> {
        let Self {
            spec,
            env,
            recorders,
            ..
        } = self;
        let outcome = env.outcome().unwrap_or(Outcome {
            winner: None,
            turn_cap: false,
            turns: env.state().turn_number,
        });
        let mut episodes = vec![];
        for (seat, recorder) in [Seat::Play, Seat::Draw].into_iter().zip(recorders) {
            let Some(recorder) = recorder else {
                continue;
            };
            match recorder.finish(seat_end(&outcome, seat)) {
                Ok(episode) => episodes.extend(episode),
                Err(error) => return Err(Box::new(abandoned(spec, &env, &error.into()))),
            }
        }
        Ok(FinishedGame {
            outcome,
            episodes,
            decisions: env.counts().policy,
            actions: env.action_log().to_vec(),
            spec,
        })
    }
}

impl AbandonedGame {
    /// A game whose environment could not be set up.
    pub fn at_start(spec: GameSpec, error: &GameError) -> Self {
        Self {
            failure: error.failure(),
            message: error.to_string(),
            turns: 0,
            decisions: [0, 0],
            spec,
        }
    }
}

fn abandoned(spec: GameSpec, env: &Env, error: &GameError) -> AbandonedGame {
    AbandonedGame {
        failure: error.failure(),
        message: error.to_string(),
        turns: env.state().turn_number,
        decisions: env.counts().policy,
        spec,
    }
}

#[cfg(test)]
#[path = "game_failure_test.rs"]
mod failure_test;
