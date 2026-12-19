//! Oracle layer 1: a different legal target for each target slot, found as
//! a maximum bipartite matching with Hopcroft-Karp (CR 115.3: one use of the
//! word "target" names different objects). The environment uses the
//! matching to try the most promising completion of a target prefix first.

use std::collections::VecDeque;

const UNMATCHED: usize = usize::MAX;

/// A maximum matching of `slots` (each the indexes of the targets it may
/// take) into `targets` targets. `result[slot]` is the matched target.
pub(crate) fn hopcroft_karp(slots: &[Vec<usize>], targets: usize) -> Vec<Option<usize>> {
    let mut slot_match = vec![UNMATCHED; slots.len()];
    let mut target_match = vec![UNMATCHED; targets];
    let mut distance = vec![0usize; slots.len()];
    while layers(slots, &slot_match, &target_match, &mut distance) {
        for slot in 0..slots.len() {
            if slot_match[slot] == UNMATCHED {
                augment(
                    slot,
                    slots,
                    &mut slot_match,
                    &mut target_match,
                    &mut distance,
                );
            }
        }
    }
    slot_match
        .into_iter()
        .map(|target| (target != UNMATCHED).then_some(target))
        .collect()
}

/// Breadth-first layers from the free slots. Returns whether a free target
/// is reachable, so an augmenting path exists.
fn layers(
    slots: &[Vec<usize>],
    slot_match: &[usize],
    target_match: &[usize],
    distance: &mut [usize],
) -> bool {
    let mut queue = VecDeque::new();
    for (slot, matched) in slot_match.iter().enumerate() {
        if *matched == UNMATCHED {
            distance[slot] = 0;
            queue.push_back(slot);
        } else {
            distance[slot] = usize::MAX;
        }
    }
    let mut found = false;
    while let Some(slot) = queue.pop_front() {
        for &target in &slots[slot] {
            let next = target_match[target];
            if next == UNMATCHED {
                found = true;
            } else if distance[next] == usize::MAX {
                distance[next] = distance[slot] + 1;
                queue.push_back(next);
            }
        }
    }
    found
}

fn augment(
    slot: usize,
    slots: &[Vec<usize>],
    slot_match: &mut [usize],
    target_match: &mut [usize],
    distance: &mut [usize],
) -> bool {
    for &target in &slots[slot] {
        let next = target_match[target];
        let extends = next == UNMATCHED
            || (distance[next] == distance[slot] + 1
                && augment(next, slots, slot_match, target_match, distance));
        if extends {
            slot_match[slot] = target;
            target_match[target] = slot;
            return true;
        }
    }
    distance[slot] = usize::MAX;
    false
}

/// Whether every slot can get a different target.
pub(crate) fn has_complete_matching(slots: &[Vec<usize>], targets: usize) -> bool {
    hopcroft_karp(slots, targets).iter().all(Option::is_some)
}

#[cfg(test)]
#[path = "matching_test.rs"]
mod tests;
