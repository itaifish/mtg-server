//! The continuous effects and rule-changing abilities of one game state,
//! computed once while a caller only reads that state.
//!
//! Every `effective_card` call gathers the continuous effects of every
//! permanent again, so a reader that asks about each permanent does work
//! that grows with the square of the battlefield. A reader that holds a
//! shared borrow of the state for its whole run, such as
//! `legal_actions::for_player`, wraps itself in `while_frozen`, and the
//! effects and rules are gathered once for that state. A cloned or other state has a
//! different address and gathers its effects as before.

use std::cell::RefCell;
use std::ptr;
use std::rc::Rc;

use crate::game::card::ObjectId;
use crate::game::state::GameState;

use super::{ContinuousEffect, RuleAbility};

thread_local! {
    static FROZEN: RefCell<Option<Frozen>> = const { RefCell::new(None) };
}

struct Frozen {
    /// Compared by address only. `while_frozen` holds a shared borrow of the
    /// state while this is set, and `GameState` has no interior
    /// mutability, so the state cannot change or move in that time.
    state: *const GameState,
    effects: Option<Rc<Vec<ContinuousEffect>>>,
    rules: Option<Rc<Vec<(ObjectId, RuleAbility)>>>,
}

/// Puts back the scope that was in place before `while_frozen`, also when
/// `read` panics.
struct Restore(Option<Frozen>);

impl Drop for Restore {
    fn drop(&mut self) {
        let previous = self.0.take();
        FROZEN.with(|frozen| *frozen.borrow_mut() = previous);
    }
}

/// Runs `read` with the continuous effects of `state` cached.
pub fn while_frozen<R>(state: &GameState, read: impl FnOnce() -> R) -> R {
    let address: *const GameState = state;
    let already = FROZEN.with(|frozen| {
        frozen
            .borrow()
            .as_ref()
            .is_some_and(|scope| ptr::eq(scope.state, address))
    });
    if already {
        return read();
    }
    let previous = FROZEN.with(|frozen| {
        frozen.borrow_mut().replace(Frozen {
            state: address,
            effects: None,
            rules: None,
        })
    });
    let _restore = Restore(previous);
    read()
}

/// The value one `slot` of the scope keeps for `state`: from the cache
/// when `state` is frozen, else from `gather`.
fn cached<T>(
    state: &GameState,
    slot: fn(&mut Frozen) -> &mut Option<Rc<T>>,
    gather: impl FnOnce() -> T,
) -> Rc<T> {
    let address: *const GameState = state;
    let cached = FROZEN.with(|frozen| {
        frozen
            .borrow_mut()
            .as_mut()
            .filter(|scope| ptr::eq(scope.state, address))
            .map(|scope| slot(scope).clone())
    });
    match cached {
        None => Rc::new(gather()),
        Some(Some(value)) => value,
        Some(None) => {
            let value = Rc::new(gather());
            FROZEN.with(|frozen| {
                if let Some(scope) = frozen.borrow_mut().as_mut() {
                    *slot(scope) = Some(Rc::clone(&value));
                }
            });
            value
        }
    }
}

/// The continuous effects of `state`, through the cache when it is frozen.
pub(super) fn effects_of(
    state: &GameState,
    gather: impl FnOnce() -> Vec<ContinuousEffect>,
) -> Rc<Vec<ContinuousEffect>> {
    cached(state, |scope| &mut scope.effects, gather)
}

/// The rule-changing static abilities of `state`, through the cache when it
/// is frozen.
pub(super) fn rules_of(
    state: &GameState,
    gather: impl FnOnce() -> Vec<(ObjectId, RuleAbility)>,
) -> Rc<Vec<(ObjectId, RuleAbility)>> {
    cached(state, |scope| &mut scope.rules, gather)
}
