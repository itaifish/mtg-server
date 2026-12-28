//! Plays the scripted steps of a scenario up to a takeover point.
//!
//! How a step picks a candidate:
//! 1. The step's seat must be the seat the environment asks, and the step's
//!    turn must be the game turn.
//! 2. The step matches every legal candidate whose description, as
//!    `describe` writes it, equals the step's action exactly. In a recipe,
//!    `{slot}` in an action stands for the card the game drew for that slot.
//! 3. A step with no pick must match exactly one candidate.
//! 4. A step with pick `n` takes the `n`th match in the order the
//!    environment lists the candidates. `n` must not pass the matches.
//!
//! What happens at each decision before the takeover:
//! 1. The next step takes the decision when its seat and turn fit and it
//!    matches a candidate. A match that breaks rule 3 or 4 is an error.
//! 2. Otherwise the deciding seat's fill list is read in order, and the
//!    first entry that matches a candidate takes its first match. An entry
//!    matches a description it equals. An entry that ends in `*` matches a
//!    description that starts with the text before the `*`.
//! 3. A decision that neither takes is an error, and so is a game turn
//!    past the next step's turn. A seat with no fill list therefore has
//!    every decision scripted. No decision is ever guessed.
//!
//! A game that takes over after `k` steps stops at the first decision the
//! step after those would take. After the last step it stops at the first
//! decision of the Storm seat with an empty stack.

use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_env::{Env, EnvConfig, EnvFault};
use thiserror::Error;

use crate::scenario::deal::{deal, DealError, Dealt};
use crate::scenario::describe::describe;
use crate::scenario::{Scenario, Step};

const LIST_SEPARATOR: &str = ", ";
const WILDCARD: char = '*';
const SLOT_OPEN: char = '{';
const SLOT_CLOSE: char = '}';
const NOBODY: &str = "nobody";
const NO_STEP_LEFT: &str = "no step is left";

#[derive(Debug, Error)]
pub enum StepError {
    #[error("the step is for the {step} seat, and {asked} decides between: {legal}")]
    Seat {
        step: &'static str,
        asked: &'static str,
        legal: String,
    },
    #[error("the step is for turn {step}, and the game is on turn {game}")]
    Turn { step: u32, game: u32 },
    #[error("no candidate is {action:?}; the candidates are: {legal}")]
    NoMatch { action: String, legal: String },
    #[error("{matches} candidates are {action:?}; the step needs a pick from #1 to #{matches}")]
    Ambiguous { action: String, matches: usize },
    #[error("the step picks #{pick} of {matches} candidates that are {action:?}")]
    Pick {
        action: String,
        pick: usize,
        matches: usize,
    },
    #[error("{step}; no fill entry of the {seat} seat matches one of: {legal}")]
    NoFill {
        /// Why the next step does not take the decision.
        step: String,
        seat: &'static str,
        legal: String,
    },
}

impl StepError {
    /// The step does not take this decision, and a fill entry may.
    fn leaves_decision(&self) -> bool {
        matches!(
            self,
            Self::Seat { .. } | Self::Turn { .. } | Self::NoMatch { .. }
        )
    }
}

#[derive(Debug, Error)]
pub enum ReplayError {
    #[error("scenario {scenario}: {source}")]
    Deal {
        scenario: String,
        #[source]
        source: DealError,
    },
    #[error("scenario {scenario}, step {number}: {source}")]
    Step {
        scenario: String,
        /// From 1, in file order.
        number: usize,
        #[source]
        source: StepError,
    },
    #[error("scenario {scenario}, step {number}: {source}")]
    Fault {
        scenario: String,
        number: usize,
        #[source]
        source: EnvFault,
    },
    #[error("scenario {scenario}: the game ended before step {number}")]
    Ended { scenario: String, number: usize },
    #[error("scenario {scenario} has {steps} steps, and a game cannot take over after {takeover}")]
    Takeover {
        scenario: String,
        steps: usize,
        takeover: usize,
    },
}

fn descriptions(env: &Env, seat: Seat) -> Vec<String> {
    let view = env.observe(seat);
    env.legal(seat)
        .candidates
        .iter()
        .map(|candidate| describe(&view, candidate))
        .collect()
}

fn candidate(position: usize) -> CandidateIndex {
    CandidateIndex(u16::try_from(position).expect("a decision lists at most u16::MAX candidates"))
}

/// The candidate `step` takes at the decision `env` waits on.
pub fn resolve(env: &Env, step: &Step) -> Result<CandidateIndex, StepError> {
    let asked = env.to_act();
    if asked != Some(step.seat) {
        return Err(StepError::Seat {
            step: step.seat.name(),
            asked: asked.map_or(NOBODY, Vocabulary::name),
            legal: asked
                .map(|seat| descriptions(env, seat).join(LIST_SEPARATOR))
                .unwrap_or_default(),
        });
    }
    let game_turn = env.state().turn_number;
    if game_turn != step.turn {
        return Err(StepError::Turn {
            step: step.turn,
            game: game_turn,
        });
    }
    let described = descriptions(env, step.seat);
    let matches: Vec<usize> = (0..described.len())
        .filter(|position| described[*position] == step.action)
        .collect();
    let action = || step.action.clone();
    let chosen = match (matches.as_slice(), step.pick) {
        ([], _) => {
            return Err(StepError::NoMatch {
                action: action(),
                legal: described.join(LIST_SEPARATOR),
            })
        }
        ([only], None) => *only,
        (several, None) => {
            return Err(StepError::Ambiguous {
                action: action(),
                matches: several.len(),
            })
        }
        (several, Some(pick)) => *pick
            .checked_sub(1)
            .and_then(|position| several.get(position))
            .ok_or_else(|| StepError::Pick {
                action: action(),
                pick,
                matches: several.len(),
            })?,
    };
    Ok(candidate(chosen))
}

/// The step that takes candidate `choice` of `seat`'s decision, for writing
/// a scenario from a game. `resolve` maps it back to `choice`.
pub fn scripted(env: &Env, seat: Seat, choice: CandidateIndex) -> Option<Step> {
    let described = descriptions(env, seat);
    let action = described.get(usize::from(choice.0))?.clone();
    let matches: Vec<usize> = (0..described.len())
        .filter(|position| described[*position] == action)
        .collect();
    let pick = matches
        .iter()
        .position(|position| *position == usize::from(choice.0))
        .filter(|_| matches.len() > 1)
        .map(|position| position + 1);
    Some(Step {
        seat,
        turn: env.state().turn_number,
        action,
        pick,
    })
}

fn fill_matches(entry: &str, description: &str) -> bool {
    match entry.strip_suffix(WILDCARD) {
        Some(start) => description.starts_with(start),
        None => description == entry,
    }
}

/// The candidate the first matching entry of `entries` takes.
fn fill(env: &Env, seat: Seat, entries: &[String]) -> Option<CandidateIndex> {
    let described = descriptions(env, seat);
    entries
        .iter()
        .find_map(|entry| {
            described
                .iter()
                .position(|description| fill_matches(entry, description))
        })
        .map(candidate)
}

/// `text` with each `{slot}` replaced by the card drawn for the slot.
fn with_picks(text: &str, picks: &[(String, String)]) -> String {
    picks.iter().fold(text.to_owned(), |text, (slot, card)| {
        text.replace(&format!("{SLOT_OPEN}{slot}{SLOT_CLOSE}"), card)
    })
}

/// The game of `scenario` after its first `takeover` steps, with the next
/// decision listed. `game_seed` deals a scenario that fixes no seed.
pub fn start(
    scenario: &Scenario,
    game_seed: u64,
    config: &EnvConfig,
    takeover: usize,
) -> Result<Env, ReplayError> {
    let dealt = deal(scenario, game_seed, config).map_err(|source| ReplayError::Deal {
        scenario: scenario.name.clone(),
        source,
    })?;
    play(scenario, dealt, takeover)
}

/// Plays the first `takeover` steps of `scenario` from its deal `dealt`.
pub fn play(scenario: &Scenario, dealt: Dealt, takeover: usize) -> Result<Env, ReplayError> {
    let name = || scenario.name.clone();
    if takeover > scenario.steps.len() {
        return Err(ReplayError::Takeover {
            scenario: name(),
            steps: scenario.steps.len(),
            takeover,
        });
    }
    let steps: Vec<Step> = scenario
        .steps
        .iter()
        .map(|step| Step {
            action: with_picks(&step.action, &dealt.picks),
            ..step.clone()
        })
        .collect();
    let fills = scenario.fill.each_ref().map(|entries| {
        entries
            .iter()
            .map(|entry| with_picks(entry, &dealt.picks))
            .collect::<Vec<String>>()
    });
    let mut env = dealt.env;
    let mut played = 0;
    loop {
        let number = played + 1;
        let failed = |source| ReplayError::Step {
            scenario: name(),
            number,
            source,
        };
        let Some(seat) = env.to_act() else {
            return Err(ReplayError::Ended {
                scenario: name(),
                number,
            });
        };
        let next = steps.get(played);
        let taken = next.map(|step| resolve(&env, step));
        let at_takeover = played == takeover
            && match &taken {
                Some(step_takes) => step_takes.is_ok(),
                None => seat == scenario.storm_seat && env.state().stack.is_empty(),
            };
        if at_takeover {
            return Ok(env);
        }
        let choice = match taken {
            Some(Ok(choice)) if played < takeover => {
                played += 1;
                choice
            }
            Some(Err(error)) if !error.leaves_decision() => return Err(failed(error)),
            Some(Err(StepError::Turn { step, game })) if game > step => {
                return Err(failed(StepError::Turn { step, game }))
            }
            other => {
                let entries = &fills[seat.index()];
                match (fill(&env, seat, entries), other) {
                    (Some(choice), _) => choice,
                    (None, Some(Err(error))) if entries.is_empty() => return Err(failed(error)),
                    (None, other) => {
                        let step = match other {
                            Some(Err(error)) => error.to_string(),
                            _ => NO_STEP_LEFT.to_owned(),
                        };
                        return Err(failed(StepError::NoFill {
                            step,
                            seat: seat.name(),
                            legal: descriptions(&env, seat).join(LIST_SEPARATOR),
                        }));
                    }
                }
            }
        };
        env.step(seat, choice)
            .map_err(|source| ReplayError::Fault {
                scenario: name(),
                number,
                source,
            })?;
    }
}
