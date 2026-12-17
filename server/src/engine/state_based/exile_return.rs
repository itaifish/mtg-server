use crate::engine::actions::etb::{enter_battlefield_under, Entry};
use crate::game::state::{Continuation, GameState};

/// CR 610.3, 610.3c: a card exiled "until [a permanent] leaves the
/// battlefield" returns to the battlefield under its owner's control as
/// soon as that permanent has left. The engine returns it with the
/// state-based actions, before a player would next receive priority.
/// CR 610.3d: cards whose exiles ended by then return at the same time.
/// Returns whether a card came back. A returning permanent that asks its
/// controller a question as it enters leaves that decision pending, and
/// enters after the answer.
pub(super) fn return_ended_exiles(state: &mut GameState) -> bool {
    if state.exiled_until_leaves.is_empty() {
        return false;
    }
    state.enter_together(|state| {
        let mut returned = false;
        while state.pending_decision.is_none() {
            let Some(card_id) = state.take_ended_exile() else {
                break;
            };
            let Some(owner) = state.objects.get(&card_id).map(|card| card.owner.clone()) else {
                continue;
            };
            let entry =
                enter_battlefield_under(state, card_id, &owner, Some(Continuation::default()));
            returned |= matches!(entry, Ok(Entry::Entered));
        }
        returned
    })
}
