use serde::{Deserialize, Serialize};

use super::super::TargetKind;
use super::ExtendedTargetKind;
use crate::game::card::PlayerId;

/// The player who must control a target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetController {
    /// CR 115.1: "that player or that planeswalker's controller", where the
    /// player or planeswalker is the target at this index.
    OfTarget(usize),
    /// CR 603.2: the player of the event that triggered the ability, such
    /// as the player who was dealt damage. `bind_event_subjects` replaces
    /// it. No target is legal before that.
    EventPlayer,
    Bound(PlayerId),
}

/// CR 601.2c: what `target` can be depends on the target chosen for
/// `of_target`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetRelation {
    pub target: usize,
    pub of_target: usize,
}

/// CR 601.2c: each relation of a requirement to another target that its
/// kinds name.
pub fn target_relations(requirements: &[Vec<TargetKind>]) -> Vec<TargetRelation> {
    let mut relations = vec![];
    for (target, kinds) in requirements.iter().enumerate() {
        let mut named = vec![];
        for kind in kinds {
            named_targets(kind, &mut named);
        }
        for of_target in named {
            let relation = TargetRelation { target, of_target };
            if of_target != target
                && of_target < requirements.len()
                && !relations.contains(&relation)
            {
                relations.push(relation);
            }
        }
    }
    relations
}

fn named_targets(kind: &TargetKind, named: &mut Vec<usize>) {
    match kind {
        TargetKind::Extended(ExtendedTargetKind::ControlledBy { kind, player }) => {
            if let TargetController::OfTarget(index) = player {
                named.push(*index);
            }
            named_targets(kind, named);
        }
        TargetKind::Extended(ExtendedTargetKind::Restricted { kind, .. }) => {
            named_targets(kind, named);
        }
        _ => {}
    }
}

pub(super) fn for_each_controller(
    kind: &mut TargetKind,
    visit: &mut impl FnMut(&mut TargetController),
) {
    match kind {
        TargetKind::Extended(ExtendedTargetKind::ControlledBy { kind, player }) => {
            visit(player);
            for_each_controller(kind, visit);
        }
        TargetKind::Extended(ExtendedTargetKind::Restricted { kind, .. }) => {
            for_each_controller(kind, visit);
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "tests_relation.rs"]
mod tests;
#[cfg(test)]
#[path = "tests_relation_each.rs"]
mod tests_each;
