use crate::engine::actions::etb::{enter_battlefield_under, Entry};
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::entry::EntryEffect;
use crate::game::effect::extended::ObjectEpoch;
use crate::game::effect::Effect;
use crate::game::state::{Continuation, GameState, ResolutionCompletion, ResolutionContext};

/// CR 610.3, 610.3c: a card exiled "until [a permanent] leaves the
/// battlefield" returns to the battlefield under its owner's control as
/// soon as that permanent has left. The engine returns it with the
/// state-based actions, before a player would next receive priority.
/// CR 610.3d: cards whose exiles ended by then return at the same time.
/// Returns whether a card came back. A returning permanent that asks its
/// controller a question as it enters leaves that decision pending. It and
/// the cards after it enter after the answer, in the same group.
pub(super) fn return_ended_exiles(state: &mut GameState) -> bool {
    if state.pending_decision.is_some() {
        return false;
    }
    let mut ended = vec![];
    while let Some(card_id) = state.take_ended_exile() {
        ended.extend(state.object_epoch(card_id));
    }
    if ended.is_empty() {
        return false;
    }
    let finishes_group = state.begin_simultaneous_entry();
    let mut returned = false;
    for (index, card) in ended.iter().enumerate() {
        let Some(owner) = state
            .objects
            .get(&card.object_id)
            .map(|exiled| exiled.owner.clone())
        else {
            continue;
        };
        let resume = return_rest(&ended[index + 1..], finishes_group);
        match enter_battlefield_under(state, card.object_id, &owner, Some(resume)) {
            Ok(Entry::Entered) => returned = true,
            // CR 610.3d, 603.6a: the group stays open, so the cards that
            // enter after the answer are seen entering with the others.
            Ok(Entry::AwaitsChoice) => return returned,
            Err(error) => tracing::error!(
                card_id = card.object_id,
                %error,
                "a card whose exile ended did not return"
            ),
        }
    }
    if finishes_group {
        state.finish_simultaneous_entry();
    }
    returned
}

/// CR 610.3d: the work that returns `rest` and then ends the group, for
/// after an answer. The last effect resolves next.
fn return_rest(rest: &[ObjectEpoch], finishes_group: bool) -> Continuation {
    let mut remaining: Vec<Effect> = vec![];
    if finishes_group {
        remaining.push(EntryEffect::Finish.into());
    }
    remaining.extend(rest.iter().rev().map(|card| {
        Effect::from(BlinkEffect::ReturnExiled {
            card: *card,
            reward: None,
        })
    }));
    Continuation::effects(
        ResolutionContext::default(),
        remaining,
        ResolutionCompletion::Nothing,
    )
}

#[cfg(test)]
#[path = "tests_exile_return_together.rs"]
mod tests_exile_return_together;
