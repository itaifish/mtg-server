//! Games in flight, advanced together. Each round plays every scripted seat
//! to the next network decision, then asks the policy once per checkpoint
//! for all the games that pinned it, so the network sees batches instead of
//! single rows. The actor and the evaluation share this loop.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::vocab::{Seat, Vocabulary};

use crate::game::{AbandonedGame, FinishedGame, Game, GameError};
use crate::policy::{Policy, PolicyError, Selection};

/// How a game left the table.
#[derive(Debug, Clone)]
pub enum Ended {
    Finished(FinishedGame),
    Abandoned(AbandonedGame),
}

/// One policy call: how many rows and how long it took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call {
    pub rows: usize,
    pub latency: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Sample with the contract's per-decision uniforms.
    Sample,
    Greedy,
}

pub struct GameTable {
    slots: Vec<Option<Game>>,
    /// The slot `advance_for` starts at, so a budget that ends a pass early
    /// does not keep the same slots waiting.
    cursor: usize,
}

fn ended(game: Game, error: Option<GameError>) -> Ended {
    match error {
        Some(error) => Ended::Abandoned(game.abandon(&error)),
        None => match game.finish() {
            Ok(finished) => Ended::Finished(finished),
            Err(abandoned) => Ended::Abandoned(*abandoned),
        },
    }
}

impl GameTable {
    pub fn new(capacity: usize) -> Self {
        Self {
            slots: (0..capacity).map(|_| None).collect(),
            cursor: 0,
        }
    }

    pub fn in_flight(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    /// The decisions the recorded seats of each game in flight have made,
    /// which become rows once the game ends.
    pub fn recorded_decisions(&self) -> Vec<u64> {
        self.slots
            .iter()
            .flatten()
            .map(|game| {
                let counts = game.env().counts().policy;
                Seat::ALL
                    .iter()
                    .filter(|seat| game.spec().seat(**seat).record)
                    .map(|seat| u64::from(counts[seat.index()]))
                    .sum::<u64>()
            })
            .collect()
    }

    pub fn free(&self) -> usize {
        self.slots.len() - self.in_flight()
    }

    /// Seats `game` in a free slot. The caller checks `free` first.
    pub fn insert(&mut self, game: Game) {
        let slot = self
            .slots
            .iter_mut()
            .find(|slot| slot.is_none())
            .expect("the caller checked for a free slot");
        *slot = Some(game);
    }

    /// `advance` over at most one pass of the slots, stopping once
    /// `budget` has passed after a slot. A game whose seats are all scripted
    /// plays to its end in one advance, so a full pass over 128 such games
    /// takes minutes, and the actor would see a stop or close a shard only
    /// that often.
    pub fn advance_for(&mut self, out: &mut Vec<Ended>, budget: Duration) {
        let started = Instant::now();
        let slots = self.slots.len();
        for step in 0..slots {
            let position = (self.cursor + step) % slots;
            if let Some(game) = self.slots[position].as_mut() {
                let error = game.advance().err();
                if error.is_some() || game.is_over() {
                    let game = self.slots[position].take().expect("the slot holds a game");
                    out.push(ended(game, error));
                }
            }
            if started.elapsed() >= budget {
                self.cursor = (position + 1) % slots;
                return;
            }
        }
    }

    /// Plays every scripted seat to its next network decision, and takes
    /// out the games that ended.
    pub fn advance(&mut self, out: &mut Vec<Ended>) {
        for slot in &mut self.slots {
            let Some(game) = slot.as_mut() else {
                continue;
            };
            let error = game.advance().err();
            if error.is_some() || game.is_over() {
                let game = slot.take().expect("the slot holds a game");
                out.push(ended(game, error));
            }
        }
    }

    /// Answers every pending decision, one policy call per checkpoint. A
    /// failed call leaves its games waiting and ends the round with the
    /// error.
    pub fn decide(
        &mut self,
        policy: &mut dyn Policy,
        choice: Choice,
        out: &mut Vec<Ended>,
    ) -> Result<Vec<Call>, PolicyError> {
        let mut groups: BTreeMap<String, (CheckpointId, Vec<usize>)> = BTreeMap::new();
        for (position, slot) in self.slots.iter().enumerate() {
            if let Some(pending) = slot.as_ref().and_then(Game::pending) {
                groups
                    .entry(pending.checkpoint.to_string())
                    .or_insert_with(|| (pending.checkpoint.clone(), vec![]))
                    .1
                    .push(position);
            }
        }
        let mut calls = vec![];
        for (checkpoint, positions) in groups.into_values() {
            let (rows, uniforms): (Vec<ObsRow>, Vec<f64>) = positions
                .iter()
                .filter_map(|position| self.slots[*position].as_ref()?.pending())
                .map(|pending| (pending.row.clone(), pending.uniform))
                .unzip();
            let selection = match choice {
                Choice::Sample => Selection::Sample(uniforms),
                Choice::Greedy => Selection::Greedy,
            };
            let started = Instant::now();
            let outcomes = policy.act(&checkpoint, &rows, &selection)?;
            calls.push(Call {
                rows: rows.len(),
                latency: started.elapsed(),
            });
            for (position, outcome) in positions.into_iter().zip(outcomes) {
                let slot = &mut self.slots[position];
                let game = slot.as_mut().expect("a grouped slot holds a game");
                if let Err(error) = game.resolve(outcome) {
                    let game = slot.take().expect("the slot holds a game");
                    out.push(ended(game, Some(error)));
                }
            }
        }
        Ok(calls)
    }

    /// Gives up every game still in flight.
    pub fn clear(&mut self) -> usize {
        let count = self.in_flight();
        self.slots.iter_mut().for_each(|slot| *slot = None);
        count
    }
}
