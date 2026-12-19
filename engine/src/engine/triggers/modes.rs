use crate::game::card::ObjectId;
use crate::game::casting::Modes;
use crate::game::effect::extended::{EffectMode, ExtendedEffect, RaisedModeMax};
use crate::game::effect::{target_requirements, Effect};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

pub(crate) const NOT_A_MODAL_TRIGGER: &str = "the ability has no modes to choose";

/// The most modes that can be chosen now. CR 603.4: a condition on the
/// number of modes is read as the modes are chosen.
pub(crate) fn mode_max(
    state: &GameState,
    max: u32,
    raised: Option<&RaisedModeMax>,
    you: &str,
    source_id: ObjectId,
) -> u32 {
    match raised {
        Some(raised)
            if state
                .condition_holds_from(&raised.condition, you, Some(source_id))
                .unwrap_or(false) =>
        {
            raised.max
        }
        _ => max,
    }
}

struct TriggerModes<'a> {
    min: u32,
    max: u32,
    modes: &'a [EffectMode],
    raised_max: Option<&'a RaisedModeMax>,
}

/// CR 700.2b: a triggered ability whose effect is a choice of modes.
fn trigger_modes(effect: &Effect) -> Option<TriggerModes<'_>> {
    let Effect::Extended(extended) = effect else {
        return None;
    };
    let ExtendedEffect::ChooseModes {
        min,
        max,
        modes,
        raised_max,
    } = extended.as_ref()
    else {
        return None;
    };
    Some(TriggerModes {
        min: *min,
        max: *max,
        modes,
        raised_max: raised_max.as_ref(),
    })
}

fn chosen_effect(modes: &[EffectMode], chosen: &[u32]) -> Effect {
    Effect::Sequence(
        Modes::in_printed_order(chosen)
            .iter()
            .filter_map(|index| modes.get(*index as usize))
            .map(|mode| mode.effect.clone())
            .collect(),
    )
}

fn set_chosen_modes(state: &mut GameState, index: usize, effect: Effect) {
    let trigger = &mut state.pending_triggers[index];
    trigger.needs_targets = !target_requirements(&effect).is_empty();
    trigger.effect = effect;
}

/// CR 700.2b, 603.3c: the controller of a modal triggered ability chooses
/// its modes as it is put on the stack, before its targets. Returns whether
/// the game now waits on that choice.
pub(super) fn choose_trigger_modes(state: &mut GameState, index: usize) -> bool {
    let trigger = &state.pending_triggers[index];
    let Some(choice) = trigger_modes(&trigger.effect) else {
        return false;
    };
    let available = u32::try_from(choice.modes.len()).unwrap_or(u32::MAX);
    if available <= choice.min {
        let every_mode: Vec<u32> = (0..available).collect();
        let effect = chosen_effect(choice.modes, &every_mode);
        set_chosen_modes(state, index, effect);
        return false;
    }
    let max = mode_max(
        state,
        choice.max,
        choice.raised_max,
        &trigger.controller,
        trigger.source_id,
    )
    .min(available);
    let source_name = state
        .objects
        .get(&trigger.source_id)
        .map_or("", |card| card.definition.name.as_str());
    let decision = PendingDecision {
        player_id: trigger.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: choice.min,
            max,
            options: choice.modes.iter().map(|mode| mode.label.clone()).collect(),
        },
        prompt: format!(
            "Choose the modes for {source_name}: {}",
            trigger.description
        ),
        continuation: Continuation::after(AnswerContinuation::TriggerModes {
            trigger_index: index,
        }),
    };
    state.pending_decision = Some(decision);
    true
}

/// Replaces the choice of modes of the trigger at `index` with the chosen
/// modes. `None` when that trigger has no modes to choose.
pub(crate) fn apply_trigger_modes(
    state: &mut GameState,
    index: usize,
    chosen: &[u32],
) -> Option<()> {
    let trigger = state.pending_triggers.get(index)?;
    let effect = chosen_effect(trigger_modes(&trigger.effect)?.modes, chosen);
    set_chosen_modes(state, index, effect);
    Some(())
}
