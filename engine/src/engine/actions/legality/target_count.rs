use crate::game::ability::{AbilityEffect, ActivatedAbility};
use crate::game::card::ObjectId;
use crate::game::effect::combo::fewest_targets;
use crate::game::effect::{Effect, TargetKind};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::super::ActionError;
use super::{check_targets_from, illegal};

pub(crate) const VARIABLE_TARGET_COUNT: &str =
    "the targets must be different, and no fewer and no more than it takes";
/// CR 601.2c: "up to one target" can be chosen with no target.
const NO_TARGETS: usize = 0;

/// CR 601.2c: the fewest of `slots` targets that `effect` can be put on the
/// stack with. `None` when every target must be chosen.
pub(crate) fn fewest_effect_targets(effect: &Effect, slots: usize) -> Option<usize> {
    fewest_targets(effect).filter(|fewest| *fewest < slots)
}

/// CR 601.2c, 602.2b: the fewest of `slots` targets that the ability can be
/// activated with. `None` when every target must be chosen.
pub(crate) fn fewest_ability_targets(ability: &ActivatedAbility, slots: usize) -> Option<usize> {
    let fewest = if ability.target_optional {
        Some(NO_TARGETS)
    } else {
        match &ability.effect {
            AbilityEffect::Effect(effect) => fewest_targets(effect),
            _ => None,
        }
    };
    fewest.filter(|fewest| *fewest < slots)
}

/// CR 601.2c, 115.3: the targets of a spell or ability that takes between
/// `fewest` and `requirements.len()` different targets. Each target is
/// checked against the requirement in its position. With no `fewest`,
/// every requirement needs a target.
pub(crate) fn check_target_count(
    state: &GameState,
    controller: &str,
    source_id: Option<ObjectId>,
    requirements: &[Vec<TargetKind>],
    fewest: Option<usize>,
    targets: &[SpellTarget],
) -> Result<(), ActionError> {
    let Some(fewest) = fewest else {
        return check_targets_from(state, controller, source_id, requirements, targets);
    };
    let distinct = targets
        .iter()
        .enumerate()
        .all(|(position, target)| !targets[..position].contains(target));
    if !(fewest..=requirements.len()).contains(&targets.len()) || !distinct {
        return Err(illegal(VARIABLE_TARGET_COUNT));
    }
    let declared = &requirements[..targets.len()];
    check_targets_from(state, controller, source_id, declared, targets)
}

#[cfg(test)]
#[path = "tests_target_count.rs"]
mod tests;
