//! CR 115.1: targets that an earlier target restricts, such as Searing
//! Blaze's "target creature that player controls".

use crate::engine::actions::legality::{RelatedTargets, TargetChoices};
use crate::game::effect::extended::target_relations;
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;

/// The legal choices of a target when the earlier target is `earlier`.
pub(super) fn related_to<'a>(
    relation: &'a RelatedTargets,
    earlier: &SpellTarget,
) -> &'a [SpellTarget] {
    relation
        .choices
        .iter()
        .find(|(choice, _)| choice == earlier)
        .map_or(&[], |(_, related)| related.as_slice())
}

/// The legal choices of a target after the targets in `chosen`, which are
/// the targets before it in order.
pub(super) fn legal_after<'a>(
    choices: &'a TargetChoices,
    chosen: &[SpellTarget],
) -> &'a [SpellTarget] {
    let related = choices.relation.as_ref().and_then(|relation| {
        let earlier = chosen.get(relation.of_target)?;
        Some(related_to(relation, earlier))
    });
    related.unwrap_or(&choices.legal)
}

/// CR 115.1: whether a later target depends on the target at `index`.
pub(super) fn restricts_a_later_target(choices: &[TargetChoices], index: usize) -> bool {
    choices
        .iter()
        .filter_map(|later| later.relation.as_ref())
        .any(|relation| relation.of_target == index)
}

/// CR 115.1: whether a target depends on an earlier target that is
/// `player`, such as Searing Blaze's creature when the player aims the
/// spell at themselves.
pub(super) fn follows_the_caster(
    player: &str,
    requirements: &[Vec<TargetKind>],
    targets: &[SpellTarget],
) -> bool {
    target_relations(requirements).iter().any(|relation| {
        targets.get(relation.target).is_some()
            && matches!(
                targets.get(relation.of_target),
                Some(SpellTarget::Player(earlier)) if earlier == player
            )
    })
}
