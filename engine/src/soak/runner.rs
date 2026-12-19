use std::any::Any;
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::game::state::{GameState, GameStatus};

use super::bot::{Anomaly, Bot, BotAction};
use super::coverage::Coverage;
use super::failure::{Failure, FailureKind};
use super::invariants::{check, serialization_round_trip, step_mark, Baseline};
use super::matchup::{new_lobby, Lobby, Matchup, SEATS};
use super::style::Style;
use super::trace::Trace;

/// A game is counted as capped after this many turns.
pub const TURN_CAP: u32 = 60;
/// A game past the turn cap is stalled when no player came closer to losing
/// in this many turns. A game that still trades damage or draws cards down
/// is long, not stuck: the soak found Ensnaring Bridge locks that end only
/// when a library runs out.
pub(crate) const STALLED_TURNS: u32 = 10;
/// A stalled game is played on for this many turns past the turn cap, and
/// fails if no player comes closer to losing in them. Day's Undoing puts a
/// graveyard back into its library, and the library takes about 110 turns
/// to draw down again.
pub(crate) const PLAY_ON_TURNS: u32 = 340;

/// Whether no player came closer to losing for `STALLED_TURNS` turns.
/// Exactly `STALLED_TURNS` is still moving.
pub(crate) fn stalled_at_turn_cap(turn: u32, last_progress: u32) -> bool {
    turn.saturating_sub(last_progress) > STALLED_TURNS
}

/// What happens to a game that is past the turn cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PastTheCap {
    /// A player came closer to losing in the last `STALLED_TURNS` turns.
    Capped,
    /// The game is stalled and goes on for up to `PLAY_ON_TURNS` turns.
    PlayedOn,
    /// The game was played on and no player came closer to losing.
    Stalled,
}

pub(crate) fn past_the_cap(turn: u32, turn_cap: u32, last_progress: u32) -> PastTheCap {
    if !stalled_at_turn_cap(turn, last_progress) {
        PastTheCap::Capped
    } else if turn > turn_cap.saturating_add(PLAY_ON_TURNS) {
        PastTheCap::Stalled
    } else {
        PastTheCap::PlayedOn
    }
}

/// Steps in a row in which nobody could act or nothing changed.
pub(crate) const STALL_LIMIT: u32 = 50;
/// Far more steps than a game takes, played on or not, so a loop that
/// keeps changing the state still ends.
const MAX_STEPS: u32 = 100_000;
/// The JSON round trip runs on every step that leaves a decision pending,
/// whose continuation is the hardest part of the state to store, and on
/// every this many steps otherwise.
pub(crate) const ROUND_TRIP_EVERY: u32 = 25;
/// The actions kept for the report of a failing game.
const TRAIL_LENGTH: usize = 25;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Won {
        seat: String,
    },
    Draw,
    /// The game went past the turn cap while a player still came closer
    /// to losing.
    Capped,
    /// A replay stopped at its step limit.
    Stopped,
    Failed(Failure),
}

/// CR 104.3: what the losing player lost the game by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum EndCause {
    /// CR 104.3b
    Life,
    /// CR 104.3c
    EmptyLibrary,
    /// CR 104.3d
    Poison,
    Other,
}

/// CR 704.5c: a player with this many poison counters loses the game.
const LETHAL_POISON: u32 = 10;

/// Where a game stops when nobody wins it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// A replay stops after this many steps.
    pub(crate) steps: Option<u32>,
    pub(crate) turns: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            steps: None,
            turns: TURN_CAP,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameReport {
    pub(crate) matchup: Matchup,
    pub(crate) seed: u64,
    /// The style the game was played with. A replay of the seed takes the
    /// same actions only with this style.
    pub(crate) style: Style,
    pub(crate) steps: u32,
    pub(crate) turns: u32,
    pub(crate) outcome: Outcome,
    /// `None` for a game with no loser.
    pub(crate) end: Option<EndCause>,
    /// The game was stalled at the turn cap and was played on.
    pub(crate) played_on: bool,
    pub(crate) anomalies: Vec<Anomaly>,
    pub(crate) coverage: Coverage,
    /// The last actions before the game ended, oldest first.
    pub(crate) trail: Vec<BotAction>,
    /// CR 702.40a: the most spells cast before one storm spell in this
    /// game.
    pub(crate) max_storm_count: u32,
    pub(crate) mulligans: [u32; SEATS.len()],
}

impl GameReport {
    #[cfg(test)]
    pub(crate) fn failure(&self) -> Option<&Failure> {
        match &self.outcome {
            Outcome::Failed(failure) => Some(failure),
            _ => None,
        }
    }
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(ToString::to_string))
        .unwrap_or_default()
}

/// What a player loses the game by: the life total (CR 104.3b), the cards
/// left to draw (CR 104.3c) and the poison counters (CR 104.3d).
pub(crate) type ProgressMark = (i32, usize, u32);

pub(crate) fn progress_marks(state: &GameState) -> Vec<ProgressMark> {
    state
        .players
        .iter()
        .map(|player| {
            let library = state
                .player_zones
                .get(&player.id)
                .map_or(0, |zones| zones.library.len());
            (player.life_total, library, player.poison_counters)
        })
        .collect()
}

/// The closest each player has been to losing: the lowest life total, the
/// smallest library and the most poison counters. Each can move only so
/// many times before the player loses, so a game that keeps moving one of
/// them ends. Life gained and a library filled again move nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lows(Vec<ProgressMark>);

impl Lows {
    pub(crate) fn of(marks: &[ProgressMark]) -> Self {
        Self(marks.to_vec())
    }

    /// Takes in the marks of a later state. Returns whether a player came
    /// closer to losing than ever before.
    pub(crate) fn lower(&mut self, marks: &[ProgressMark]) -> bool {
        let mut moved = false;
        for ((low_life, low_library, high_poison), (life, library, poison)) in
            self.0.iter_mut().zip(marks)
        {
            if life < low_life {
                *low_life = *life;
                moved = true;
            }
            if library < low_library {
                *low_library = *library;
                moved = true;
            }
            if poison > high_poison {
                *high_poison = *poison;
                moved = true;
            }
        }
        moved
    }
}

fn finished_outcome(state: &GameState) -> Outcome {
    let winners: Vec<&str> = state
        .players
        .iter()
        .filter(|player| !player.has_lost)
        .map(|player| player.id.as_str())
        .collect();
    match winners.as_slice() {
        [seat] => Outcome::Won {
            seat: seat.to_string(),
        },
        _ => Outcome::Draw,
    }
}

/// `marks` are the progress marks before the step that ended the game. A
/// player who has lost has left the game with every card (CR 800.4a), so
/// the library is read from before the loss.
fn end_cause(state: &GameState, marks: &[ProgressMark]) -> Option<EndCause> {
    let (loser, (_, library, _)) = state
        .players
        .iter()
        .zip(marks)
        .find(|(player, _)| player.has_lost)?;
    Some(if loser.life_total <= 0 {
        EndCause::Life
    } else if loser.poison_counters >= LETHAL_POISON {
        EndCause::Poison
    } else if *library == 0 {
        EndCause::EmptyLibrary
    } else {
        EndCause::Other
    })
}

/// Plays one game from the lobby with the bot driving both seats. With
/// `step_limit`, the game stops after that many steps.
#[cfg(test)]
pub(crate) fn play(
    matchup: Matchup,
    seed: u64,
    style: Style,
    step_limit: Option<u32>,
) -> GameReport {
    let limits = Limits {
        steps: step_limit,
        ..Default::default()
    };
    play_traced(matchup, seed, style, limits, None)
}

/// `play` up to `limits`, with a summary of every turn written to `trace`.
pub(crate) fn play_traced(
    matchup: Matchup,
    seed: u64,
    style: Style,
    limits: Limits,
    trace: Option<&mut Trace>,
) -> GameReport {
    play_observed(matchup, seed, style, limits, trace, &mut |_, _| {})
}

/// Sees the game before each step, with the number of the step.
pub(crate) type Observer<'a> = dyn FnMut(&GameState, u32) + 'a;

/// `play_traced`, with the game shown to `observe` before each step.
pub(crate) fn play_observed(
    matchup: Matchup,
    seed: u64,
    style: Style,
    limits: Limits,
    mut trace: Option<&mut Trace>,
    observe: &mut Observer,
) -> GameReport {
    let Lobby { mut state, lines } = new_lobby(matchup, seed, style);
    let baseline = Baseline::of(&state);
    let mut bot = Bot::new(seed, style);
    for line in lines {
        bot.coverage.count(line);
    }
    let mut trail: VecDeque<BotAction> = VecDeque::with_capacity(TRAIL_LENGTH);
    let mut stalled = 0;
    let mut steps = 0;
    let mut last_marks = progress_marks(&state);
    let mut lows = Lows::of(&last_marks);
    let mut last_progress = state.turn_number;
    let mut played_on = false;
    let mut max_storm_count = 0;
    let outcome = loop {
        let is_past_the_cap = state.turn_number > limits.turns;
        if state.status == GameStatus::Finished {
            break match serialization_round_trip(&state) {
                Ok(()) if is_past_the_cap => Outcome::Capped,
                Ok(()) => finished_outcome(&state),
                Err(failure) => Outcome::Failed(failure),
            };
        }
        last_marks = progress_marks(&state);
        if lows.lower(&last_marks) {
            last_progress = state.turn_number;
        }
        if is_past_the_cap {
            match past_the_cap(state.turn_number, limits.turns, last_progress) {
                PastTheCap::Capped => break Outcome::Capped,
                PastTheCap::PlayedOn => played_on = true,
                PastTheCap::Stalled => {
                    break Outcome::Failed(Failure::new(
                        FailureKind::TurnCap,
                        format!(
                            "no winner after {} turns, and no player has come closer to losing \
                             since turn {last_progress}",
                            state.turn_number - 1
                        ),
                    ))
                }
            }
        }
        if steps >= MAX_STEPS {
            break Outcome::Failed(Failure::new(
                FailureKind::StepCap,
                format!("{MAX_STEPS} steps on turn {}", state.turn_number),
            ));
        }
        if limits.steps.is_some_and(|limit| steps >= limit) {
            break Outcome::Stopped;
        }
        steps += 1;
        observe(&state, steps);
        let before = step_mark(&state);
        let actions_before = state.action_count;
        let status_before = state.status;
        let result = catch_unwind(AssertUnwindSafe(|| bot.step(&mut state)));
        let progressed = match result {
            Err(payload) => {
                break Outcome::Failed(Failure::new(FailureKind::Panic, panic_message(&*payload)))
            }
            Ok(Err(failure)) => break Outcome::Failed(failure),
            Ok(Ok(None)) => false,
            Ok(Ok(Some(action))) => {
                if let Some(trace) = trace.as_deref_mut() {
                    trace.observe(&state, Some(&action));
                }
                if trail.len() == TRAIL_LENGTH {
                    trail.pop_front();
                }
                trail.push_back(action);
                state.action_count != actions_before
                    || state.status != status_before
                    || step_mark(&state) != before
            }
        };
        max_storm_count = state
            .turn_trackers
            .storm_counts
            .iter()
            .fold(max_storm_count, |most, count| most.max(*count));
        stalled = if progressed { 0 } else { stalled + 1 };
        if stalled >= STALL_LIMIT {
            break Outcome::Failed(Failure::new(
                FailureKind::SoftLock,
                format!(
                    "nobody acted for {STALL_LIMIT} steps: turn {} {:?}, priority {}, stack {}, \
                     pending {:?}",
                    state.turn_number,
                    state.phase,
                    state.priority_player().id,
                    state.stack.len(),
                    state
                        .pending_decision
                        .as_ref()
                        .map(|decision| &decision.kind)
                ),
            ));
        }
        let round_trip = state.pending_decision.is_some() || steps % ROUND_TRIP_EVERY == 0;
        if let Err(failure) = check(&state, &baseline, before, round_trip) {
            break Outcome::Failed(failure);
        }
    };
    GameReport {
        matchup,
        seed,
        style,
        steps,
        turns: state.turn_number,
        outcome,
        end: end_cause(&state, &last_marks),
        played_on,
        anomalies: bot.anomalies,
        coverage: bot.coverage,
        trail: trail.into(),
        max_storm_count,
        mulligans: SEATS.map(|seat| {
            state
                .get_player(seat)
                .map_or(0, |player| player.pregame.mulligan_count)
        }),
    }
}
