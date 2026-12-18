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

/// The relation of each requirement that names another target. A
/// requirement with kinds that name two other targets gets the first one.
pub fn target_relations(requirements: &[Vec<TargetKind>]) -> Vec<TargetRelation> {
    requirements
        .iter()
        .enumerate()
        .filter_map(|(target, kinds)| {
            let of_target = kinds.iter().find_map(related_target)?;
            Some(TargetRelation { target, of_target })
        })
        .collect()
}

fn related_target(kind: &TargetKind) -> Option<usize> {
    match kind {
        TargetKind::Extended(ExtendedTargetKind::ControlledBy { kind, player }) => match player {
            TargetController::OfTarget(index) => Some(*index),
            TargetController::EventPlayer | TargetController::Bound(_) => related_target(kind),
        },
        TargetKind::Extended(ExtendedTargetKind::Restricted { kind, .. }) => related_target(kind),
        _ => None,
    }
}

/// Calls `visit` with each `TargetController` in `kind`.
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
