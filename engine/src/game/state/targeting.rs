use std::collections::BTreeSet;

use crate::game::card::ObjectId;
use crate::game::event::GameEvent;
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::zone::ZoneType;

use super::GameState;

const ABILITY_SUFFIX: &str = " ability";

impl GameState {
    /// CR 115.1, 702.21a: each permanent that the stack entry `entry_id`
    /// targets becomes its target now, once however many times it is
    /// targeted. CR 602.2: an activated ability is logged here, as it is
    /// put on the stack.
    pub(crate) fn announce_targets(&mut self, entry_id: ObjectId) {
        self.log_activated(entry_id);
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
        self.counter_stack_entry_to(entry_id, ZoneType::Graveyard);
    }

    /// CR 701.6a: as `counter_stack_entry`, but a spell that is countered
    /// this way can go to another zone, such as Force of Negation's exile.
    pub(crate) fn counter_stack_entry_to(&mut self, entry_id: ObjectId, destination: ZoneType) {
        // CR 101.2: a spell that can't be countered stays on the stack.
        let cant_be_countered = self
            .objects
            .get(&entry_id)
            .is_some_and(|card| card.definition.casting.cant_be_countered)
            || self
                .cast_record(entry_id)
                .is_some_and(|record| record.cant_be_countered);
        if cant_be_countered {
            return;
        }
        let protected_spell = self.stack.contains(&entry_id)
            && self.stack.entry(entry_id).is_some_and(|entry| {
                self.spells_cant_be_countered(&entry.controller)
                    || self.spells_cant_be_countered_this_turn(&entry.controller)
            });
        if protected_spell {
            return;
        }
        if self.stack.entry(entry_id).is_some() {
            self.log_countered(entry_id);
        }
        if self.stack.contains(&entry_id) {
            if destination == ZoneType::Graveyard {
                self.send_to_graveyard(entry_id);
            } else {
                self.move_object(entry_id, destination);
            }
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
