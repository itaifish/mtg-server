use super::tests_control_support::{choose_objects, legal_objects};
use super::tests_rakdos_support::answer_first;
use super::tests_support::{in_library, resolve};
use crate::game::card::ObjectId;
use crate::game::state::{DecisionKind, GameState};

pub(super) const GORYOS: &str = "Goryo's Vengeance";
pub(super) const ATRAXA: &str = "Atraxa, Grand Unifier";
pub(super) const GRISELBRAND: &str = "Griselbrand";
pub(super) const EPHEMERATE: &str = "Ephemerate";
pub(super) const SOLITUDE: &str = "Solitude";
pub(super) const BEARS: &str = "Grizzly Bears";
pub(super) const FROG: &str = "Psychic Frog";
pub(super) const RIDDLER: &str = "Quantum Riddler";
pub(super) const CONSIGN: &str = "Consign to Memory";
pub(super) const THOUGHTSEIZE: &str = "Thoughtseize";
pub(super) const TEFERI: &str = "Teferi, Time Raveler";
pub(super) const ISLAND: &str = "Island";
pub(super) const PLAINS: &str = "Plains";
pub(super) const SWAMP: &str = "Swamp";
pub(super) const GORYOS_MANA: u32 = 2;
/// Enough cards that two Atraxa reveals and a Griselbrand draw find cards.
const LIBRARY_SIZE: usize = 30;
const LIBRARY_CARD: &str = ISLAND;

/// Fills `owner`'s library with Islands.
pub(super) fn stock_library(state: &mut GameState, owner: &str) {
    in_library(state, owner, &[LIBRARY_CARD; LIBRARY_SIZE]);
}

/// Resolves the stack until it is empty. A choice of objects takes the
/// first legal object, or `target` when it is legal. Every other decision
/// takes its first answer.
pub(super) fn settle_choosing(state: &mut GameState, target: Option<ObjectId>) {
    loop {
        answer_choosing(state, target);
        if state.stack.is_empty() {
            return;
        }
        resolve(state);
    }
}

/// Answers decisions as `settle_choosing` does until none is pending, and
/// leaves the stack as it is.
pub(super) fn answer_choosing(state: &mut GameState, target: Option<ObjectId>) {
    while let Some(decision) = &state.pending_decision {
        if !matches!(decision.kind, DecisionKind::ChooseObjects { .. }) {
            answer_first(state);
            continue;
        }
        let player_id = decision.player_id.clone();
        let legal = legal_objects(state);
        let chosen = target
            .filter(|wanted| legal.contains(wanted))
            .or_else(|| legal.first().copied());
        choose_objects(state, &player_id, &Vec::from_iter(chosen));
    }
}

pub(super) fn on_battlefield(state: &GameState, object_id: ObjectId) -> bool {
    state.battlefield.contains(&object_id)
}
