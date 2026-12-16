use std::slice;

use crate::engine::actions::cast::cost_to_cast;
use crate::engine::actions::legality::{castable_ways, legal_targets_from};
use crate::game::card::ObjectId;
use crate::game::casting::CastWay;
use crate::game::effect::TargetKind;
use crate::game::mana::ManaCost;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::spell_target_requirements;

/// CR 601.2f: what a spell costs when one of its targets is one of
/// `targets`. "This spell costs {2} less to cast if it targets a blue
/// spell" gives one when some legal targets are blue spells and some are
/// not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetedCost {
    pub mana_cost: ManaCost,
    pub targets: Vec<SpellTarget>,
}

/// The cost of a cast action.
pub(super) struct ListedCost {
    /// What every choice of targets pays, or the cost without the targets
    /// when the choices pay different costs.
    pub(super) mana_cost: ManaCost,
    pub(super) targeted: Option<TargetedCost>,
}

/// CR 601.2f: the total cost of the spell, with X as zero, for each way
/// its targets can change it. The targets are those of `requirements`, one
/// list of kinds for each target.
pub(super) fn listed_cost(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    way: CastWay,
    requirements: &[Vec<TargetKind>],
) -> Option<ListedCost> {
    let untargeted = cost_to_cast(state, player_id, object_id, way)?;
    let unchanged = ListedCost {
        mana_cost: untargeted.clone(),
        targeted: None,
    };
    let definition = &state.objects.get(&object_id)?.definition;
    if definition.casting.target_reduction.is_none() {
        return Some(unchanged);
    }
    let changes_cost = |target: &SpellTarget| {
        state
            .cost_to_cast_at(player_id, object_id, way, slice::from_ref(target))
            .is_some_and(|cost| cost != untargeted)
    };
    let legal: Vec<Vec<SpellTarget>> = requirements
        .iter()
        .map(|kinds| legal_targets_from(state, player_id, Some(object_id), kinds))
        .collect();
    let mut targets: Vec<SpellTarget> = vec![];
    for target in legal.iter().flatten() {
        if !targets.contains(target) && changes_cost(target) {
            targets.push(target.clone());
        }
    }
    if targets.is_empty() {
        return Some(unchanged);
    }
    let Some(mana_cost) = state.cost_to_cast_at(player_id, object_id, way, &targets) else {
        return Some(unchanged);
    };
    // One matching target is enough, so every choice pays the lower cost
    // when one of the requirements has no other legal target.
    let is_certain = legal
        .iter()
        .any(|choices| choices.iter().all(|target| targets.contains(target)));
    Some(if is_certain {
        ListedCost {
            mana_cost,
            targeted: None,
        }
    } else {
        ListedCost {
            targeted: Some(TargetedCost { mana_cost, targets }),
            ..unchanged
        }
    })
}

/// The lower cost of a spell the player can cast now, and the targets that
/// give it, when only some of the legal targets do. `None` when every
/// choice of targets pays the cost that the cast action lists.
pub fn targeted_cost(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Option<TargetedCost> {
    let ways = castable_ways(state, player_id, object_id).ok()?;
    let definition = &state.objects.get(&object_id)?.definition;
    let requirements = spell_target_requirements(definition);
    listed_cost(state, player_id, object_id, *ways.first()?, &requirements)?.targeted
}
