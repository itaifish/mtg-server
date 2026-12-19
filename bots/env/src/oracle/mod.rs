//! The oracle decides which candidates of a decision point have a completion
//! the engine accepts. Layer 1 matches target slots (`matching`), layer 2
//! checks mana payments with a max-flow (`flow`), and layer 3 searches the
//! remaining choices of a cast on copies of the game, previewing each with
//! the engine. The search visits at most a budget of nodes per point.

use std::cell::Cell;

pub(crate) mod flow;
pub(crate) mod matching;

/// The search nodes the oracle may still visit for one decision point.
#[derive(Debug)]
pub(crate) struct Budget {
    left: Cell<u32>,
}

impl Budget {
    pub(crate) fn new(nodes: u32) -> Self {
        Self {
            left: Cell::new(nodes),
        }
    }

    /// Takes one node. Returns false once the budget is spent.
    pub(crate) fn spend(&self) -> bool {
        let left = self.left.get();
        if left == 0 {
            return false;
        }
        self.left.set(left - 1);
        true
    }

    pub(crate) fn spent(&self, total: u32) -> u32 {
        total - self.left.get()
    }
}
