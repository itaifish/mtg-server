use crate::game::card::ObjectId;
use crate::game::casting::{CastChoice, CastRequest, ModeEffect, Modes};
use crate::game::effect::extended::{bind_x_in_kinds, target_relations};
use crate::game::effect::{target_requirements, Effect, TargetKind};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState};

use super::super::legality::{check_targets_from, illegal, target_choices, ILLEGAL_TARGET};
use super::super::target_prompt::target_count_prompt;
use super::super::ActionError;
use super::ask::ask;
use super::TOO_MANY_TARGETS;

/// CR 601.2c: the targets of each chosen mode, in printed order. `None`
/// means the game now waits on a decision for the next mode's targets.
///
/// Targets that came with the request are split between the modes. With
/// none, each mode that has targets asks for them.
pub(super) fn mode_targets(
    state: &mut GameState,
    player_id: &str,
    request: &mut CastRequest,
    modes: &Modes,
    chosen: &[u32],
    x: u32,
) -> Result<Option<Vec<Vec<SpellTarget>>>, ActionError> {
    let chosen_modes: Vec<&ModeEffect> = chosen
        .iter()
        .filter_map(|index| modes.options.get(*index as usize))
        .map(|mode| &mode.effect)
        .collect();
    let needs_no_targets = chosen_modes
        .iter()
        .all(|mode| mode.fixed_target_count() == Some(0));
    let given = request
        .targets
        .as_ref()
        .filter(|_| request.mode_targets.is_empty() && !request.asked)
        .filter(|targets| !targets.is_empty() || needs_no_targets);

    let per_mode = match given {
        Some(targets) => modes.split_targets(chosen, targets).map_err(illegal)?,
        None => {
            let caster = (player_id, Some(request.object_id));
            // CR 601.2c, 115.1: targets that are not legal together are
            // not chosen, so the mode asks for its targets again.
            let refused = request
                .mode_targets
                .iter()
                .zip(&chosen_modes)
                .position(|(targets, mode)| !related_targets_fit(state, caster, mode, x, targets));
            if let Some(index) = refused {
                request.mode_targets.truncate(index);
            }
            while request.mode_targets.len() < chosen_modes.len() {
                let mode = chosen_modes[request.mode_targets.len()];
                match mode_target_decision(state, caster, mode, x)? {
                    Some((kind, prompt)) => {
                        let choice = CastChoice::ModeTargets;
                        ask(state, player_id, request.clone(), choice, kind, prompt);
                        return Ok(None);
                    }
                    None => request.mode_targets.push(vec![]),
                }
            }
            request.mode_targets.clone()
        }
    };

    let within_limits = chosen_modes
        .iter()
        .zip(&per_mode)
        .all(|(mode, targets)| match mode {
            ModeEffect::Fixed(_) => true,
            ModeEffect::PerTarget { limit, .. } => targets.len() <= limit.max(x) as usize,
        });
    if !within_limits {
        return Err(illegal(TOO_MANY_TARGETS));
    }
    Ok(Some(per_mode))
}

/// The decision that asks for the targets of one mode, or `None` for a
/// mode that takes none now. A mode with a target that has no legal choice
/// cannot be cast (CR 601.2c).
fn mode_target_decision(
    state: &GameState,
    caster: (&str, Option<ObjectId>),
    mode: &ModeEffect,
    x: u32,
) -> Result<Option<(DecisionKind, String)>, ActionError> {
    let (effect, limit) = match mode {
        ModeEffect::Fixed(effect) => (effect, None),
        ModeEffect::PerTarget { limit, effect } => (effect, Some(limit.max(x))),
    };
    let mut legal: Vec<SpellTarget> = vec![];
    let mut required = 0;
    let requirements = requirements_with_x(effect, x);
    for choices in target_choices(state, caster, &requirements, None) {
        let candidates = choices.legal;
        if candidates.is_empty() && limit.is_none() {
            return Err(illegal(ILLEGAL_TARGET));
        }
        required += 1;
        for target in candidates {
            if !legal.contains(&target) {
                legal.push(target);
            }
        }
    }

    let available = u32::try_from(legal.len()).unwrap_or(u32::MAX);
    let (min, max) = match limit {
        None => (required, required),
        Some(limit) => (0, limit.min(available)),
    };
    if max == 0 {
        return Ok(None);
    }
    Ok(Some((
        DecisionKind::ChooseObjects {
            min,
            max,
            legal,
            reveal_hidden: false,
            // One object can be the target of two different requirements.
            allow_repeats: limit.is_none(),
        },
        target_count_prompt(min, max),
    )))
}

fn requirements_with_x(effect: &Effect, x: u32) -> Vec<Vec<TargetKind>> {
    let mut requirements = target_requirements(effect);
    for kinds in &mut requirements {
        bind_x_in_kinds(kinds, x);
    }
    requirements
}

/// CR 115.1: whether `targets` are legal together for a mode with a target
/// that depends on another of its targets. Any other mode passes.
fn related_targets_fit(
    state: &GameState,
    (controller, source_id): (&str, Option<ObjectId>),
    mode: &ModeEffect,
    x: u32,
    targets: &[SpellTarget],
) -> bool {
    let ModeEffect::Fixed(effect) = mode else {
        return true;
    };
    let requirements = requirements_with_x(effect, x);
    target_relations(&requirements).is_empty()
        || check_targets_from(state, controller, source_id, &requirements, targets).is_ok()
}

#[cfg(test)]
#[path = "tests_mode_relation.rs"]
mod tests_mode_relation;
#[cfg(test)]
#[path = "tests_relation_support.rs"]
pub(super) mod tests_relation_support;
