use super::tests_support::{answer, resolve, ALICE};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, GameState};

pub(super) const VALAKUT: &str = "Valakut, the Molten Pinnacle";
pub(super) const MOUNTAIN: &str = "Mountain";
pub(super) const FOREST: &str = "Forest";
pub(super) const DRYAD: &str = "Dryad of the Ilysian Grove";
pub(super) const EXPLORER: &str = "Icetill Explorer";
pub(super) const INVIGORATOR: &str = "Hexhaven Invigorator";
pub(super) const STARTING_LIFE: i32 = 20;
pub(super) const VALAKUT_DAMAGE: i32 = 3;

/// Answers the pending target choice with `target`, when the engine asks.
pub(super) fn target_if_asked(state: &mut GameState, target: SpellTarget) {
    if state.pending_decision.is_some() {
        answer(state, ALICE, DecisionAnswer::Objects(vec![target]));
    }
}

/// Resolves the top of the stack and says yes to its "you may".
pub(super) fn resolve_saying_yes(state: &mut GameState) {
    resolve(state);
    answer(state, ALICE, DecisionAnswer::YesNo(true));
}
