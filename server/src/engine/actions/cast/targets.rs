use crate::game::casting::{CastChoice, CastRequest, ModeEffect, Modes};
use crate::game::effect::extended::bind_x_in_kinds;
use crate::game::effect::target_requirements;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState};

use super::super::legality::{illegal, legal_targets, ILLEGAL_TARGET};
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
            while request.mode_targets.len() < chosen_modes.len() {
                let mode = chosen_modes[request.mode_targets.len()];
                match mode_target_decision(state, player_id, mode, x)? {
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
    player_id: &str,
    mode: &ModeEffect,
    x: u32,
) -> Result<Option<(DecisionKind, String)>, ActionError> {
    let (effect, limit) = match mode {
        ModeEffect::Fixed(effect) => (effect, None),
        ModeEffect::PerTarget { limit, effect } => (effect, Some(limit.max(x))),
    };
    let mut legal: Vec<SpellTarget> = vec![];
    let mut required = 0;
    for mut kinds in target_requirements(effect) {
        bind_x_in_kinds(&mut kinds, x);
        let candidates = legal_targets(state, player_id, &kinds);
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
