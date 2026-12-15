use std::collections::BTreeSet;

use crate::game::card::ObjectId;
use crate::game::event::GameEvent;
use crate::game::stack::{SpellTarget, StackEntryKind};

use super::GameState;

const ABILITY_SUFFIX: &str = " ability";

impl GameState {
    /// CR 115.1, 702.21a: each permanent that the stack entry `entry_id`
    /// targets becomes its target now, once however many times it is
    /// targeted.
    pub(crate) fn announce_targets(&mut self, entry_id: ObjectId) {
        let Some(entry) = self.stack.entry(entry_id) else {
            return;
        };
        let controller = entry.controller.clone();
        let targeted: BTreeSet<ObjectId> = entry
            .targets
            .iter()
            .filter_map(|target| match target {
                SpellTarget::Object(object_id) => Some(*object_id),
                SpellTarget::Player(_) => None,
            })
            .filter(|object_id| self.battlefield.contains(object_id))
            .collect();
        for object_id in targeted {
            self.emit_event(&GameEvent::BecameTarget {
                object_id,
                entry_id,
                controller: controller.clone(),
            });
        }
    }

    /// CR 701.6a: a countered spell goes to its owner's graveyard,
    /// and a countered ability leaves the stack.
    pub(crate) fn counter_stack_entry(&mut self, entry_id: ObjectId) {
        if self.stack.contains(&entry_id) {
            self.send_to_graveyard(entry_id);
        } else {
            self.stack.remove_ability(entry_id);
        }
    }

    /// The name of the spell, or of the source of the ability, on the
    /// stack.
    pub(crate) fn stack_entry_name(&self, entry_id: ObjectId) -> String {
        let Some(entry) = self.stack.entry(entry_id) else {
            return String::new();
        };
        let name = self
            .objects
            .get(&entry.source_id())
            .map(|card| card.definition.name.clone())
            .unwrap_or_default();
        match entry.kind {
            StackEntryKind::Spell { .. } => name,
            StackEntryKind::Ability { .. } => format!("{name}{ABILITY_SUFFIX}"),
        }
    }
}
