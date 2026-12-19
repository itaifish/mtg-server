use crate::game::card::ObjectId;
use crate::game::casting::{
    bestow_target_requirements, AlternativeCostKind, CastWay, CastingRules,
};
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::targets::legal_targets_from;

/// CR 702.103a, 303.4a: the kinds of the one target of a bestowed spell.
pub(crate) fn bestow_target_kinds() -> Vec<TargetKind> {
    bestow_target_requirements().into_iter().flatten().collect()
}

/// CR 601.2c: every creature that `player_id` can target with the card
/// cast with bestow.
pub(crate) fn bestow_targets(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Vec<SpellTarget> {
    legal_targets_from(state, player_id, Some(object_id), &bestow_target_kinds())
}

/// Whether `way` casts a card with these rules for a bestow cost.
pub(crate) fn is_bestow(rules: &CastingRules, way: CastWay) -> bool {
    let CastWay::Alternative(index) = way else {
        return false;
    };
    rules
        .alternative_costs
        .get(index)
        .is_some_and(|cost| cost.kind == AlternativeCostKind::Bestow)
}
