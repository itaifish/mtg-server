use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::engine::actions::pregame::revealable_opening_hand_cards;
use mtg_engine::game::state::{GameState, GameStatus, Player};
use mtg_engine::replay::{has_started, GameLog};
use mtg_engine::soak::pregame_action_for;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::fallback::{last_resort, Fallback};
#[cfg(test)]
use super::follow_trail::FollowTrail;
use super::policy::SeatPolicy;
use super::trained::{Decided, TrainedError, TrainedSeat};

/// Mixed into the seat's seed so the mulligan heuristic draws from a
/// separate stream.
const PREGAME_STREAM: u64 = 0x5EA7_D2A3_0000_0002;
/// The most decisions the trained policy makes in one turn. A policy that
/// never passes would add actions to the game without end. Past this many,
/// the purposeful bot, which limits its repeated actions, plays the rest of
/// the turn.
pub const MAX_POLICY_DECISIONS_PER_TURN: u32 = 400;
const NO_LOG_MESSAGE: &str = "the game has no log";
const LOG_BEHIND_MESSAGE: &str = "the log ends before the stored game";

/// Who chose the actions of a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The mulligan heuristic, which also played the pregame in training.
    Pregame,
    /// The bot environment, for a decision with one legal candidate or a
    /// payment its payment macro makes. The policy never saw these in
    /// training either.
    Forced,
    Policy,
    /// The purposeful bot, after the trained policy had no legal action.
    Fallback,
    /// A pass or a concession, after the purposeful bot had none either.
    LastResort,
}

#[derive(Debug, Clone)]
pub struct Decision {
    pub actions: Vec<GameAction>,
    pub source: Source,
}

impl Decision {
    fn one(action: GameAction, source: Source) -> Self {
        Self {
            actions: vec![action],
            source,
        }
    }

    pub fn concession() -> Self {
        Self::one(GameAction::Concede, Source::LastResort)
    }
}

/// Who plays the decision the seat is on. Each action the engine refuses
/// moves the seat one step down, and an accepted decision moves it back to
/// the trained policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Trust {
    Policy,
    Fallback,
    Pass,
    Concede,
}

/// The part of the game's log a seat needs before its next decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogNeed {
    Nothing,
    FromStart,
    /// The logged actions from this sequence number on.
    After(usize),
}

/// The part of the game's log that was read for a seat.
pub enum LogRead {
    Nothing,
    /// The whole log, or `None` when the game has none.
    FromStart(Option<Box<GameLog>>),
    After(Vec<LoggedAction>),
}

/// Whether the seat followed the log up to the stored game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Caught {
    Up,
    /// The log holds actions that are newer than the stored game the caller
    /// read, so the caller reads the game again.
    StoredGameBehind,
}

enum Trained {
    /// The game has not started, or the seat has not read its log yet.
    NotFollowing,
    Following(Box<TrainedSeat>),
    /// The environment cannot follow this game. The purposeful bot plays it.
    Lost,
}

/// The policy's decisions in one turn.
#[derive(Debug, Clone, Copy, Default)]
struct TurnCount {
    turn: u32,
    decisions: u32,
}

/// The seat the server plays in one game.
pub struct BotSeat {
    bot_id: String,
    seed: u64,
    trained: Trained,
    fallback: Fallback,
    pregame: ChaCha8Rng,
    trust: Trust,
    policy_turn: TurnCount,
    policy_decisions_per_turn: u32,
}

/// The player the server plays in `state`, if it plays one.
pub fn bot_player(state: &GameState) -> Option<&Player> {
    state.players.iter().find(|player| player.bot)
}

/// Whether the game waits on `bot_id`: for the play order, for a mulligan
/// or a keep, for a card of the opening hand that may be revealed
/// (CR 103.6), or for an action or an answer during the game.
pub fn waits_on(state: &GameState, bot_id: &str) -> bool {
    match state.status {
        GameStatus::ChoosingPlayOrder => state.play_order_chooser.as_deref() == Some(bot_id),
        GameStatus::ResolvingMulligans => state
            .get_player(bot_id)
            .is_some_and(|player| !player.pregame.has_kept),
        GameStatus::InProgress => {
            state.player_to_act().map(String::as_str) == Some(bot_id)
                || (state.pending_decision.is_none()
                    && !revealable_opening_hand_cards(state, bot_id).is_empty())
        }
        GameStatus::WaitingForPlayers | GameStatus::Finished => false,
    }
}

impl BotSeat {
    pub fn new(bot_id: impl Into<String>, seed: u64) -> Self {
        Self {
            bot_id: bot_id.into(),
            seed,
            trained: Trained::NotFollowing,
            fallback: Fallback::new(seed),
            pregame: ChaCha8Rng::seed_from_u64(seed ^ PREGAME_STREAM),
            trust: Trust::Policy,
            policy_turn: TurnCount::default(),
            policy_decisions_per_turn: MAX_POLICY_DECISIONS_PER_TURN,
        }
    }

    /// Lowers the policy's decisions per turn, so a test reaches the limit.
    #[cfg(test)]
    pub fn limit_policy_decisions(&mut self, per_turn: u32) {
        self.policy_decisions_per_turn = per_turn;
    }

    pub fn bot_id(&self) -> &str {
        &self.bot_id
    }

    /// The part of the log the seat needs before it decides in `state`.
    pub fn log_need(&self, state: &GameState) -> LogNeed {
        match &self.trained {
            Trained::NotFollowing if has_started(state.status) => LogNeed::FromStart,
            Trained::Following(seat) => LogNeed::After(seat.logged()),
            Trained::NotFollowing | Trained::Lost => LogNeed::Nothing,
        }
    }

    /// Has the trained policy follow each state of `read`, and checks that
    /// it reaches `state`. When the log does not replay or ends before
    /// `state`, the purposeful bot plays the game.
    pub fn follow(&mut self, read: LogRead, state: &GameState) -> Caught {
        let followed = match (read, &mut self.trained) {
            (LogRead::FromStart(log), _) => self.start_following(log.as_deref()),
            (LogRead::After(actions), Trained::Following(seat)) => {
                seat.catch_up(&actions).map_err(|error| error.to_string())
            }
            (LogRead::Nothing, _) | (LogRead::After(_), Trained::NotFollowing | Trained::Lost) => {
                Ok(())
            }
        };
        let caught = followed.and_then(|()| match &self.trained {
            Trained::Following(seat) if seat.action_count() < state.action_count => {
                Err(LOG_BEHIND_MESSAGE.to_string())
            }
            Trained::Following(seat) if seat.action_count() > state.action_count => {
                Ok(Caught::StoredGameBehind)
            }
            Trained::Following(_) | Trained::NotFollowing | Trained::Lost => Ok(Caught::Up),
        });
        caught.unwrap_or_else(|error| {
            tracing::error!(
                game_id = %state.game_id,
                %error,
                "the trained policy cannot follow the game, so the purposeful bot plays it"
            );
            self.trained = Trained::Lost;
            Caught::Up
        })
    }

    fn start_following(&mut self, log: Option<&GameLog>) -> Result<(), String> {
        let log = log.ok_or_else(|| NO_LOG_MESSAGE.to_string())?;
        let mut seat = TrainedSeat::adopt(&log.starting_state, &self.bot_id, self.seed)
            .map_err(|error: TrainedError| error.to_string())?;
        seat.catch_up(&log.actions)
            .map_err(|error| error.to_string())?;
        self.trained = Trained::Following(Box::new(seat));
        Ok(())
    }

    /// What the trained policy followed, when it follows the game.
    #[cfg(test)]
    pub fn trail(&self) -> Option<&FollowTrail> {
        match &self.trained {
            Trained::Following(seat) => Some(seat.trail()),
            Trained::NotFollowing | Trained::Lost => None,
        }
    }

    /// The engine refused an action of the decision. Returns false when the
    /// seat has nothing left to try.
    pub fn refused(&mut self) -> bool {
        let (next, more) = match self.trust {
            Trust::Policy => (Trust::Fallback, true),
            Trust::Fallback => (Trust::Pass, true),
            Trust::Pass => (Trust::Concede, true),
            Trust::Concede => (Trust::Concede, false),
        };
        self.trust = next;
        more
    }

    /// The engine accepted every action of the decision.
    pub fn accepted(&mut self) {
        self.trust = Trust::Policy;
    }

    /// The actions of the seat's next decision, or `None` when the game does
    /// not wait on the seat. The trained policy decides in the state it
    /// followed last, so `follow` comes first. When the server has
    /// no policy, or the policy fails or picks a candidate that is not
    /// listed, the purposeful bot plays the decision. When that fails too,
    /// the seat passes or concedes, so the game never stalls on the seat.
    pub fn decide(
        &mut self,
        state: &GameState,
        policy: Option<&dyn SeatPolicy>,
    ) -> Option<Decision> {
        if !waits_on(state, &self.bot_id) {
            return None;
        }
        if self.trust == Trust::Policy {
            let action = pregame_action_for(&mut self.pregame, state, &self.bot_id);
            if let Some(action) = action {
                return Some(Decision::one(action, Source::Pregame));
            }
            let decided = policy.and_then(|policy| self.policy_actions(state, policy));
            if let Some(decided) = decided {
                let source = if decided.picks == 0 {
                    Source::Forced
                } else {
                    Source::Policy
                };
                return Some(Decision {
                    actions: decided.actions,
                    source,
                });
            }
        }
        if self.trust <= Trust::Fallback {
            match self.fallback.actions(state, &self.bot_id) {
                Ok(actions) => {
                    return Some(Decision {
                        actions,
                        source: Source::Fallback,
                    })
                }
                Err(error) => tracing::error!(
                    game_id = %state.game_id,
                    turn = state.turn_number,
                    %error,
                    "the purposeful bot has no action for the bot's decision"
                ),
            }
        }
        let action = if self.trust <= Trust::Pass {
            last_resort(state, &self.bot_id)
        } else {
            GameAction::Concede
        };
        Some(Decision::one(action, Source::LastResort))
    }

    /// The policy's decisions this turn before the one it is asked for now.
    fn decisions_this_turn(&self, state: &GameState) -> u32 {
        if self.policy_turn.turn == state.turn_number {
            self.policy_turn.decisions
        } else {
            0
        }
    }

    fn policy_actions(&mut self, state: &GameState, policy: &dyn SeatPolicy) -> Option<Decided> {
        let decisions = self.decisions_this_turn(state);
        let Trained::Following(seat) = &mut self.trained else {
            return None;
        };
        self.policy_turn = TurnCount {
            turn: state.turn_number,
            decisions: decisions.saturating_add(1),
        };
        let limit = self.policy_decisions_per_turn;
        if decisions >= limit {
            if decisions == limit {
                tracing::warn!(
                    game_id = %state.game_id,
                    turn = state.turn_number,
                    limit,
                    "the trained policy used its decisions for this turn, so the purposeful bot plays the rest of it"
                );
            }
            return None;
        }
        match seat.decide(policy) {
            Ok(decided) => Some(decided),
            Err(error) => {
                tracing::warn!(
                    game_id = %state.game_id,
                    turn = state.turn_number,
                    %error,
                    "the trained policy has no action for the bot's decision, so the purposeful bot plays it"
                );
                None
            }
        }
    }
}
