use crate::engine::actions::legality::{fewest_effect_targets, target_choices};
use crate::game::card::PlayerId;
use crate::game::effect::target_requirements;
use crate::game::event::PendingTrigger;
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

mod modes;
mod order;

pub(crate) use modes::{apply_trigger_modes, mode_max, NOT_A_MODAL_TRIGGER};
pub(crate) use order::{apply_trigger_order, place_trigger_first};

/// CR 603.3b: puts the abilities that triggered on the stack in APNAP order.
/// Each player chooses the order of the abilities they control.
/// CR 603.3c: a modal ability gets its modes as it goes on the stack.
/// CR 603.3d: an ability with targets gets them as it goes on the stack. If
/// its controller has to choose, the game waits on `pending_decision` and the
/// abilities that are left stay in `pending_triggers`.
pub fn process_pending_triggers(state: &mut GameState) {
    while state.pending_decision.is_none() {
        order::clear_finished_order(state);
        let Some(index) = next_trigger_index(state) else {
            // Abilities of players who left the game.
            state.pending_triggers.clear();
            state.triggers_ordered_by = None;
            return;
        };
        let controller = state.pending_triggers[index].controller.clone();
        if order::ask_trigger_order(state, &controller) {
            return;
        }
        if modes::choose_trigger_modes(state, index) {
            return;
        }
        let trigger = &state.pending_triggers[index];
        let requirements = target_requirements(&trigger.effect);
        let fewest = fewest_effect_targets(&trigger.effect, requirements.len());
        let controller = (trigger.controller.as_str(), Some(trigger.source_id));
        let candidates: Vec<Vec<SpellTarget>> =
            target_choices(state, controller, &requirements, fewest)
                .into_iter()
                .map(|choices| choices.legal)
                .collect();

        if candidates.iter().any(Vec::is_empty) {
            if trigger.target_optional {
                // CR 115.6, 601.2c: "up to one target" can be zero.
                put_trigger_on_stack(state, index, vec![]);
            } else {
                // CR 603.3d: an ability with no legal target is removed.
                state.pending_triggers.remove(index);
            }
        } else if candidates.is_empty() {
            // CR 603.3d, 601.2c: an ability requires targets only for the
            // modes chosen for it, so one with no target asks nothing.
            put_trigger_on_stack(state, index, vec![]);
        } else if !trigger.target_optional && candidates.iter().all(|options| options.len() == 1) {
            let targets = candidates.into_iter().flatten().collect();
            put_trigger_on_stack(state, index, targets);
        } else {
            state.pending_decision = Some(target_decision(state, trigger, &candidates, index));
        }
    }
}

/// CR 101.4: the index in `pending_triggers` of the ability that goes on
/// the stack next. `None` if no player in the game controls one.
pub(crate) fn next_trigger_index(state: &GameState) -> Option<usize> {
    let players = state.living_turn_order.len();
    (0..players)
        .map(|offset| &state.living_turn_order[(state.active_player_index + offset) % players])
        .find_map(|player_id| controlled_trigger_index(state, player_id))
}

fn controlled_trigger_index(state: &GameState, player_id: &PlayerId) -> Option<usize> {
    state
        .pending_triggers
        .iter()
        .position(|trigger| trigger.controller == *player_id)
}

/// CR 117.4: a new object on the stack starts a new round of passes.
pub(crate) fn put_trigger_on_stack(state: &mut GameState, index: usize, targets: Vec<SpellTarget>) {
    let trigger = state.pending_triggers.remove(index);
    let entry_id = state.push_to_stack(StackEntry::triggered_ability(trigger, targets));
    state.announce_targets(entry_id);
    state.players_passed.clear();
}

/// Whether the game waits on the targets of a triggered ability. Nothing
/// else asks a player to choose objects.
pub(crate) fn is_target_decision(decision: &PendingDecision) -> bool {
    matches!(
        decision.continuation.answer,
        AnswerContinuation::TriggerTargets { .. }
    )
}

/// Whether the game waits on the modes or targets of a triggered ability
/// that is being put on the stack.
pub(crate) fn is_trigger_decision(decision: &PendingDecision) -> bool {
    matches!(
        decision.continuation.answer,
        AnswerContinuation::TriggerTargets { .. }
            | AnswerContinuation::TriggerModes { .. }
            | AnswerContinuation::TriggerOrder
            | AnswerContinuation::TriggerFirst { .. }
    )
}

fn target_decision(
    state: &GameState,
    trigger: &PendingTrigger,
    candidates: &[Vec<SpellTarget>],
    trigger_index: usize,
) -> PendingDecision {
    let mut legal: Vec<SpellTarget> = vec![];
    for target in candidates.iter().flatten() {
        if !legal.contains(target) {
            legal.push(target.clone());
        }
    }

    let source_name = state
        .objects
        .get(&trigger.source_id)
        .map_or("", |card| card.definition.name.as_str());
    let count = u32::try_from(candidates.len()).unwrap_or(u32::MAX);
    let min = if trigger.target_optional { 0 } else { count };
    // CR 115.3: "up to N targets" uses the word "target" once, so the
    // targets must differ.
    let allow_repeats = fewest_effect_targets(&trigger.effect, candidates.len()).is_none();

    PendingDecision {
        player_id: trigger.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min,
            max: count,
            legal,
            reveal_hidden: false,
            allow_repeats,
        },
        prompt: format!("Choose targets for {source_name}: {}", trigger.description),
        continuation: Continuation::after(AnswerContinuation::TriggerTargets { trigger_index }),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_modes;
#[cfg(test)]
mod tests_order;
#[cfg(test)]
mod tests_order_choice;
#[cfg(test)]
mod tests_related_targets;
#[cfg(test)]
mod tests_targetless_mode;
#[cfg(test)]
mod tests_targets;
