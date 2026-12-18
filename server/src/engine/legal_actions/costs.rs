use std::slice;

use crate::engine::actions::cast::cost_to_cast;
use crate::game::card::ObjectId;
use crate::game::casting::{AlternativeCostKind, CastWay};
use crate::game::mana::ManaCost;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::TargetRequirement;

/// CR 601.2f: what a spell costs when one of its targets is one of
/// `targets`. "This spell costs {2} less to cast if it targets a blue
/// spell" gives one when some legal targets are blue spells and some are
/// not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetedCost {
    pub mana_cost: ManaCost,
    pub targets: Vec<SpellTarget>,
}

/// CR 118.9, 601.2f: an alternative cost the card can be cast for now, and
/// its total cost with X as zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlternativeWayCost {
    pub kind: AlternativeCostKind,
    pub mana_cost: ManaCost,
    /// The parts of the cost that are not mana, such as "Exile a white
    /// card from your hand". `None` when the cost is only mana.
    pub description: Option<String>,
}

/// The cost of a cast action.
pub(super) struct ListedCost {
    /// What every choice of targets pays, or the cost without the targets
    /// when the choices pay different costs.
    pub(super) mana_cost: ManaCost,
    pub(super) targeted: Option<TargetedCost>,
}

/// CR 601.2f: the total cost of the spell, with X as zero, for each way
/// its targets can change it. The caster must choose a target for each of
/// the first `required` requirements.
pub(super) fn listed_cost(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    way: CastWay,
    (requirements, required): (&[TargetRequirement], usize),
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
    let legal = || {
        requirements
            .iter()
            .map(|requirement| &requirement.legal_targets)
    };
    let mut targets: Vec<SpellTarget> = vec![];
    for target in legal().flatten() {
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
    // when a requirement that must have a target has no other legal target.
    let is_certain = legal()
        .take(required)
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

/// One entry for each kind of alternative cost in `ways`. A card can have
/// two costs of one kind, and the first one in `ways` is the one a cast
/// with that kind pays.
pub(super) fn alternative_costs(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    ways: &[CastWay],
) -> Vec<AlternativeWayCost> {
    let Some(card) = state.objects.get(&object_id) else {
        return vec![];
    };
    let mut listed: Vec<AlternativeWayCost> = vec![];
    for way in ways {
        let CastWay::Alternative(index) = *way else {
            continue;
        };
        let Some(cost) = card.definition.casting.alternative_costs.get(index) else {
            continue;
        };
        if listed.iter().any(|entry| entry.kind == cost.kind) {
            continue;
        }
        if let Some(mana_cost) = cost_to_cast(state, player_id, object_id, *way) {
            listed.push(AlternativeWayCost {
                kind: cost.kind,
                mana_cost,
                description: cost.components_text(),
            });
        }
    }
    listed
}
