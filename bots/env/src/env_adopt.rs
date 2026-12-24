//! A game that started outside the environment, such as one a server holds
//! for a person who plays against a bot. The server applies every action
//! and the environment follows the game:
//! 1. `adopt` takes the game once both seats kept their hands, before the
//!    first action.
//! 2. `follow` moves to each later state, so each seat's handles and
//!    revealed cards match what the seat saw.
//! 3. `open_decision` lists the decision the game waits on. A caller that wants a
//!    choice without changing the followed game lists and steps a clone.

use std::cell::RefCell;
use std::sync::Arc;

use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::view::DecisionPoint;
use mtg_bots_contract::vocab::{DecisionKind, Seat, Vocabulary};
use mtg_engine::game::state::GameState;

use super::{setup_fault, DecisionCounts, Env};
use crate::config::EnvConfig;
use crate::fault::EnvFault;
use crate::handles::SeatHandles;
use crate::lists::{kept_copies, SeatCopies};
use crate::seats::Seats;
use crate::tree::Memo;

/// An adopted game was not started from a seed of the environment, so
/// `game_seed` and `policy_seed` report this value.
const ADOPTED_SEED: u64 = 0;

impl Env {
    /// The environment of the game `start`, which has kept hands and no
    /// action yet. Both lists must fit the deck tokens of the observation,
    /// as in `new`.
    pub fn adopt(start: &GameState, config: &EnvConfig) -> Result<Self, EnvFault> {
        let seats = Seats::new(start).ok_or_else(|| setup_fault("the game has no turn order"))?;
        let tables = Tables::embedded();
        let mut seat_copies = Vec::with_capacity(Seat::ALL.len());
        for seat in Seat::ALL {
            let copies = kept_copies(start, seats.id(*seat), tables).map_err(|reason| {
                EnvFault::IllegalList {
                    seat: *seat,
                    reason,
                }
            })?;
            seat_copies.push(copies);
        }
        let copies: [SeatCopies; 2] = seat_copies
            .try_into()
            .map_err(|_| setup_fault("the game does not have two seats"))?;
        let mut env = Self {
            start: Arc::new(start.clone()),
            state: start.clone(),
            seats,
            config: config.clone(),
            game_seed: ADOPTED_SEED,
            policy_seed: ADOPTED_SEED,
            handles: [SeatHandles::default(), SeatHandles::default()],
            copies,
            log: vec![],
            building: None,
            shown: None,
            prefix: vec![],
            game_step: 0,
            counts: DecisionCounts::default(),
            outcome: None,
            empty: DecisionPoint {
                kind: DecisionKind::PriorityAction,
                candidates: vec![],
            },
            memo: RefCell::new(Memo::default()),
        };
        env.sync();
        Ok(env)
    }

    /// Moves to `state`, the adopted game after more engine actions, and
    /// updates what each seat sees. No decision is listed until `open_decision`.
    pub fn follow(&mut self, state: &GameState) {
        self.state.clone_from(state);
        self.memo.borrow_mut().clear();
        self.building = None;
        self.shown = None;
        self.prefix.clear();
        self.outcome = None;
        self.sync();
    }

    /// Lists the decision the followed game waits on, and takes every forced
    /// and macro decision on the way, as `step` does after a choice. The
    /// actions it takes are in `action_log`.
    pub fn open_decision(&mut self) -> Result<(), EnvFault> {
        self.check_end();
        self.refresh()
    }
}
