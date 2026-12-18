use super::tests_support::{add_mana, answer, cast, resolve, ALICE};
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, GameState};

pub(super) const BEARS: &str = "Grizzly Bears";
pub(super) const MASTODON: &str = "Siege Mastodon";
pub(super) const MOUNTAIN: &str = "Mountain";
pub(super) const BOLT: &str = "Lightning Bolt";
pub(super) const LAVA_SPIKE: &str = "Lava Spike";
pub(super) const BOLTWAVE: &str = "Boltwave";
pub(super) const STARTING_LIFE: i32 = 20;
pub(super) const SPELL_DAMAGE: i32 = 3;
const SETTLE_LIMIT: usize = 8;

/// Adds `red` red mana to the caster's pool and casts the card with it.
pub(super) fn cast_with_red(
    state: &mut GameState,
    player_id: &str,
    card: ObjectId,
    red: u32,
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    add_mana(state, player_id, ManaType::Red, red);
    cast(state, player_id, card, targets)
}

/// Answers the pending target choice with `target`, when the engine asks.
pub(super) fn target_if_asked(state: &mut GameState, target: SpellTarget) {
    if state.pending_decision.is_some() {
        answer(state, ALICE, DecisionAnswer::Objects(vec![target]));
    }
}

/// Both players pass until the stack is empty or a decision waits.
pub(super) fn settle(state: &mut GameState) {
    for _ in 0..SETTLE_LIMIT {
        if state.stack.is_empty() || state.pending_decision.is_some() {
            return;
        }
        resolve(state);
    }
}

pub(super) fn damage_marked(state: &GameState, object_id: ObjectId) -> u32 {
    state.objects[&object_id].damage_marked
}
