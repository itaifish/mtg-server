//! Collects one seat's decisions through one game into an `Episode`.

use mtg_bots_contract::episode::{
    CheckpointId, Decision, Episode, EpisodeEnd, EpisodeGame, PolicyStep, Steps,
};
use mtg_bots_contract::view::CandidateIndex;

use crate::encoder::EncodedDecision;
use crate::error::EncodeError;

/// Who chooses the actions of an episode, and what each step records.
pub trait Behavior {
    type Step;

    fn decision(step: &Self::Step) -> &Decision;

    fn into_steps(self, steps: Vec<Self::Step>) -> Steps;
}

/// The purposeful bot, for behavior cloning. A step records no behavior
/// probability and no value.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cloned;

impl Behavior for Cloned {
    type Step = Decision;

    fn decision(step: &Decision) -> &Decision {
        step
    }

    fn into_steps(self, steps: Vec<Decision>) -> Steps {
        Steps::Cloned(steps)
    }
}

/// A network checkpoint, pinned for the whole game.
#[derive(Debug, Clone)]
pub struct Checkpoint(pub CheckpointId);

impl Behavior for Checkpoint {
    type Step = PolicyStep;

    fn decision(step: &PolicyStep) -> &Decision {
        &step.decision
    }

    fn into_steps(self, steps: Vec<PolicyStep>) -> Steps {
        Steps::Policy {
            checkpoint: self.0,
            steps,
        }
    }
}

/// One seat's trajectory under construction. `push` checks each decision as
/// it arrives, so a bad decision fails where the actor made it rather than
/// when the episode is written.
#[derive(Debug, Clone)]
pub struct EpisodeWriter<B: Behavior> {
    game: EpisodeGame,
    behavior: B,
    steps: Vec<B::Step>,
}

impl<B: Behavior> EpisodeWriter<B> {
    pub fn new(game: EpisodeGame, behavior: B) -> Self {
        Self {
            game,
            behavior,
            steps: Vec::new(),
        }
    }

    pub fn game(&self) -> &EpisodeGame {
        &self.game
    }

    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    fn decision(
        &self,
        encoded: EncodedDecision,
        action: CandidateIndex,
    ) -> Result<Decision, EncodeError> {
        let deck = encoded.row().deck();
        if deck != self.game.deck {
            return Err(EncodeError::DeckMismatch {
                episode: self.game.deck.0,
                row: deck.0,
            });
        }
        if let Some(previous) = self.steps.last().map(|step| B::decision(step).game_step()) {
            if encoded.game_step() <= previous {
                return Err(EncodeError::GameStepOrder {
                    previous,
                    game_step: encoded.game_step(),
                });
            }
        }
        Ok(Decision::new(
            encoded.game_step(),
            encoded.turn(),
            encoded.kind(),
            encoded.into_row(),
            action,
        )?)
    }

    /// The finished episode, or `None` when the seat made no decision. The
    /// actor counts a `None` in `EmptyEpisodes` and writes nothing.
    pub fn finish(self, end: EpisodeEnd) -> Result<Option<Episode>, EncodeError> {
        if self.steps.is_empty() {
            return Ok(None);
        }
        let steps = self.behavior.into_steps(self.steps);
        Ok(Some(Episode::new(self.game, steps, end)?))
    }
}

impl EpisodeWriter<Cloned> {
    pub fn push(
        &mut self,
        encoded: EncodedDecision,
        action: CandidateIndex,
    ) -> Result<(), EncodeError> {
        let decision = self.decision(encoded, action)?;
        self.steps.push(decision);
        Ok(())
    }
}

impl EpisodeWriter<Checkpoint> {
    /// `logp` is the behavior log-probability of `action`. `value` is a
    /// diagnostic the learner never trains on.
    pub fn push(
        &mut self,
        encoded: EncodedDecision,
        action: CandidateIndex,
        logp: f32,
        value: Option<f32>,
    ) -> Result<(), EncodeError> {
        let decision = self.decision(encoded, action)?;
        self.steps.push(PolicyStep {
            decision,
            logp,
            value,
        });
        Ok(())
    }
}
