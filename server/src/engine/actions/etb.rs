use crate::game::ability::{AbilityCost, StaticAbility};
use crate::game::card::{CardInstance, ObjectId};
use crate::game::counter::CounterType;
use crate::game::event::EventModification;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};
use crate::game::zone::ZoneType;

use super::legality::{check_costs, illegal, OBJECT_NOT_FOUND};
use super::selector::condition_holds;
use super::ActionError;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Entered,
    /// The object stays where it is until its controller answers
    /// `GameState::pending_decision`.
    AwaitsChoice,
}

/// CR 614.12: applies the replacement effects of the object that change how
/// it enters, then puts it on the battlefield.
pub(crate) fn enter_battlefield(
    state: &mut GameState,
    object_id: ObjectId,
) -> Result<Entry, ActionError> {
    enter_battlefield_resuming(state, object_id, None)
}

/// Enters a permanent, and resumes `resume` after a payment decision. A
/// token made by a resolving effect passes the work that follows it.
pub(crate) fn enter_battlefield_resuming(
    state: &mut GameState,
    object_id: ObjectId,
    resume: Option<Continuation>,
) -> Result<Entry, ActionError> {
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
    let controller = card.controller().clone();

    let mut tapped = false;
    let mut payment: Option<Vec<AbilityCost>> = None;
    for modification in self_replacements(card) {
        match modification {
            EventModification::EntersTapped => tapped = true,
            EventModification::EntersTappedUnless(condition) => {
                if !condition_holds(state, condition, &controller)? {
                    tapped = true;
                }
            }
            // `put_on_battlefield` adds the counters.
            EventModification::EntersWith { .. } => {}
            EventModification::ChooseOrElse { cost, fallback } => match fallback.as_ref() {
                EventModification::EntersTapped => payment = Some(cost.clone()),
                unsupported => return Err(unimplemented_modification(unsupported)),
            },
            unsupported @ (EventModification::Prevent
            | EventModification::RedirectToZone(_)
            | EventModification::ReplaceWith(_)) => {
                return Err(unimplemented_modification(unsupported));
            }
        }
    }

    let Some(costs) = payment else {
        put_on_battlefield(state, object_id, tapped);
        return Ok(Entry::Entered);
    };

    match check_costs(state, &controller, object_id, &costs) {
        Ok(()) => {
            state.pending_decision = Some(payment_choice(
                controller, object_id, tapped, costs, resume,
            )?);
            Ok(Entry::AwaitsChoice)
        }
        // CR 119.4: a player who cannot pay is not offered the payment.
        Err(ActionError::Illegal(_)) => {
            put_on_battlefield(state, object_id, true);
            Ok(Entry::Entered)
        }
        Err(error) => Err(error),
    }
}

/// CR 110.5b: a permanent enters untapped unless an effect says otherwise.
/// CR 400.7: it is a new object, so nothing from an earlier time on the
/// battlefield stays on it.
pub(crate) fn put_on_battlefield(state: &mut GameState, object_id: ObjectId, tapped: bool) {
    state.move_object(object_id, ZoneType::Battlefield);

    let Some(card) = state.objects.get_mut(&object_id) else {
        return;
    };
    card.tapped = tapped;
    // CR 302.6
    card.summoning_sick = true;
    card.damage_marked = 0;
    card.counters.clear();
    for (counter, count) in enters_with_counters(card) {
        card.add_counters(counter, count);
    }
}

/// CR 614.12: the replacement effects of the object that change only how
/// that object enters.
fn self_replacements(card: &CardInstance) -> impl Iterator<Item = &EventModification> {
    card.definition
        .abilities
        .static_in(ZoneType::Battlefield)
        .iter()
        .filter_map(|ability| {
            let StaticAbility::Replacement {
                modification,
                is_self_replacement,
                ..
            } = ability;
            is_self_replacement.then_some(modification)
        })
}

/// CR 614.1c
fn enters_with_counters(card: &CardInstance) -> Vec<(CounterType, u32)> {
    self_replacements(card)
        .filter_map(|modification| match modification {
            EventModification::EntersWith { counter, count } => Some((counter.clone(), *count)),
            _ => None,
        })
        .collect()
}

/// CR 614.12a: the controller may pay `costs` so that the permanent enters
/// untapped.
fn payment_choice(
    player_id: String,
    object_id: ObjectId,
    tapped: bool,
    costs: Vec<AbilityCost>,
    resume: Option<Continuation>,
) -> Result<PendingDecision, ActionError> {
    let prompt = format!("Pay {}?", costs_text(&costs)?);
    Ok(PendingDecision {
        player_id,
        kind: DecisionKind::YesNo,
        prompt,
        continuation: Continuation::after(AnswerContinuation::EnterBattlefield {
            object_id,
            tapped,
            costs,
            then: resume.map(Box::new),
        }),
    })
}

fn costs_text(costs: &[AbilityCost]) -> Result<String, ActionError> {
    let parts = costs
        .iter()
        .map(|cost| match cost {
            AbilityCost::PayLife(amount) => Ok(format!("{amount} life")),
            unsupported => Err(ActionError::Unimplemented(format!(
                "a prompt for the cost {unsupported:?}"
            ))),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(parts.join(" and "))
}

fn unimplemented_modification(modification: &EventModification) -> ActionError {
    ActionError::Unimplemented(format!("the replacement effect {modification:?}"))
}
