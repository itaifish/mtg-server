use crate::engine::triggers::{is_target_choice, next_trigger_index, put_trigger_on_stack};
use crate::game::card::CardType;
use crate::game::effect::target_requirements;
use crate::game::stack::SpellTarget;
use crate::game::state::{ChoiceEffect, ChoiceKind, GameState, PendingChoice};

use super::etb::put_on_battlefield;
use super::legality::{check_targets, illegal, pay_costs, validate_player};
use super::priority::process_auto_passes;
use super::{check_state_and_triggers, ActionError};

pub(crate) const NO_PENDING_CHOICE: &str = "no pending choice";
pub(crate) const NOT_YOUR_CHOICE: &str = "not your choice to make";
pub(crate) const NOT_A_YES_NO_CHOICE: &str = "the pending choice is not a yes or no choice";
pub(crate) const NOT_A_TARGET_CHOICE: &str = "the pending choice is not a choice of targets";
const CHOICE_OF_EFFECT: &str = "a choice that resolves an effect";

/// Answers a pending yes or no choice. The choice stays pending if the
/// answer cannot be carried out.
pub fn resolve_choice(
    state: &mut GameState,
    player_id: &str,
    answer: bool,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let choice = pending_choice_of(state, player_id)?;
    let ChoiceKind::YesNo { yes, no } = &choice.kind else {
        return Err(illegal(NOT_A_YES_NO_CHOICE));
    };
    let effect = if answer { yes.clone() } else { no.clone() };

    apply_choice_effect(state, player_id, &effect)?;
    state.pending_choice = None;
    finish_choice(state)
}

/// CR 603.3d: the controller of a triggered ability chooses its targets as
/// the ability goes on the stack.
pub fn choose_trigger_targets(
    state: &mut GameState,
    player_id: &str,
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let choice = pending_choice_of(state, player_id)?;
    let index = next_trigger_index(state)
        .filter(|&index| {
            is_target_choice(choice) && state.pending_triggers[index].controller == player_id
        })
        .ok_or_else(|| illegal(NOT_A_TARGET_CHOICE))?;

    let requirements = target_requirements(&state.pending_triggers[index].effect);
    check_targets(state, player_id, &requirements, &targets)?;

    state.pending_choice = None;
    put_trigger_on_stack(state, index, targets);
    finish_choice(state)
}

fn pending_choice_of<'a>(
    state: &'a GameState,
    player_id: &str,
) -> Result<&'a PendingChoice, ActionError> {
    let choice = state
        .pending_choice
        .as_ref()
        .ok_or_else(|| illegal(NO_PENDING_CHOICE))?;
    if choice.player_id != player_id {
        return Err(illegal(NOT_YOUR_CHOICE));
    }
    Ok(choice)
}

/// The game goes on from where the choice stopped it.
fn finish_choice(state: &mut GameState) -> Result<(), ActionError> {
    state.record_action();
    check_state_and_triggers(state);
    process_auto_passes(state)
}

fn apply_choice_effect(
    state: &mut GameState,
    player_id: &str,
    effect: &ChoiceEffect,
) -> Result<(), ActionError> {
    match effect {
        ChoiceEffect::EnterBattlefield {
            object_id,
            tapped,
            costs,
        } => {
            pay_costs(state, player_id, *object_id, costs)?;

            // CR 305.2: a land that waited in its controller's hand for
            // this choice is a land play. A permanent spell and a token
            // wait in no zone.
            let is_land_play = state.is_in_hand(player_id, *object_id)
                && state
                    .objects
                    .get(object_id)
                    .is_some_and(|card| card.definition.card_types.contains(&CardType::Land));

            put_on_battlefield(state, *object_id, *tapped);
            if is_land_play {
                state.lands_played_this_turn += 1;
            }
            Ok(())
        }
        ChoiceEffect::ResolveEffect(_) => Err(ActionError::Unimplemented(CHOICE_OF_EFFECT.into())),
        ChoiceEffect::Nothing => Ok(()),
    }
}
