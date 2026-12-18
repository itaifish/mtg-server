use crate::game::card::ObjectId;
use crate::game::effect::extended::target_relations;
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::targets::{is_legal_target_after, legal_targets_from};

/// CR 601.2c: the choices for one target of a spell or ability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TargetChoices {
    /// CR 115.1: every player and object that can be this target. For a
    /// target with a relation, each is legal with some choice of the other
    /// target.
    pub(crate) legal: Vec<SpellTarget>,
    pub(crate) relation: Option<RelatedTargets>,
}

/// CR 115.1: the choices for a target that depends on an earlier one, such
/// as "target creature that player controls".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedTargets {
    /// The index of the earlier target.
    pub of_target: usize,
    /// Each legal choice of the earlier target, with the legal choices of
    /// this target when the earlier target is that one.
    pub choices: Vec<(SpellTarget, Vec<SpellTarget>)>,
}

/// CR 601.2c, 115.1: the choices for each target of `requirements`, in
/// order. `fewest` is the fewest targets the spell or ability takes, or
/// `None` when it takes every one.
///
/// A target that an earlier target restricts lists its choices for each
/// choice of the earlier one. When the spell or ability must have both
/// targets, each of the two lists only the choices that leave a legal
/// choice for the other. A target that names a later target is listed
/// without the relation, and `check_targets_from` still checks it.
pub(crate) fn target_choices(
    state: &GameState,
    (controller, source_id): (&str, Option<ObjectId>),
    requirements: &[Vec<TargetKind>],
    fewest: Option<usize>,
) -> Vec<TargetChoices> {
    let mut choices: Vec<TargetChoices> = requirements
        .iter()
        .map(|kinds| TargetChoices {
            legal: legal_targets_from(state, controller, source_id, kinds),
            relation: None,
        })
        .collect();
    let required = fewest.unwrap_or(requirements.len());
    for relation in target_relations(requirements) {
        let (target, of_target) = (relation.target, relation.of_target);
        if of_target >= target {
            continue;
        }
        let kinds = &requirements[target];
        let mut by_earlier: Vec<(SpellTarget, Vec<SpellTarget>)> = choices[of_target]
            .legal
            .iter()
            .map(|earlier| {
                let related = choices[target]
                    .legal
                    .iter()
                    .filter(|candidate| {
                        is_legal_target_after(
                            state,
                            (controller, source_id),
                            kinds,
                            candidate,
                            (of_target, earlier),
                        )
                    })
                    .cloned()
                    .collect();
                (earlier.clone(), related)
            })
            .collect();
        if target < required {
            by_earlier.retain(|(_, related)| !related.is_empty());
            choices[of_target]
                .legal
                .retain(|earlier| by_earlier.iter().any(|(choice, _)| choice == earlier));
        }
        choices[target].legal.retain(|candidate| {
            by_earlier
                .iter()
                .any(|(_, related)| related.contains(candidate))
        });
        choices[target].relation = Some(RelatedTargets {
            of_target,
            choices: by_earlier,
        });
    }
    choices
}

#[cfg(test)]
#[path = "tests_relations.rs"]
mod tests;
