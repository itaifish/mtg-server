use serde::{Deserialize, Serialize};

use crate::game::card::ObjectId;
use crate::game::event::GameEvent;
use crate::game::zone::ZoneType;

use super::GameState;

const OPEN_GROUP: &str =
    "a player receives priority while permanents entering together are still held";

/// CR 603.6a: permanents that one effect puts onto the battlefield at the
/// same time. The events of their entry wait until every one of them is
/// there, so each enters ability sees the others.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SimultaneousEntry {
    entered: Vec<ObjectId>,
    events: Vec<GameEvent>,
}

impl SimultaneousEntry {
    /// The object of an event that is part of entering the battlefield.
    fn entering_object(event: &GameEvent) -> Option<ObjectId> {
        match event {
            GameEvent::ZoneChange {
                object_id,
                to: ZoneType::Battlefield,
                ..
            }
            | GameEvent::EnteredTapped { object_id, .. } => Some(*object_id),
            _ => None,
        }
    }
}

impl GameState {
    /// Starts a group of permanents that enter the battlefield together. A
    /// group that is already open stays open. Returns whether this call
    /// opened the group, so the caller knows to finish it.
    pub fn begin_simultaneous_entry(&mut self) -> bool {
        let opens_group = self.simultaneous_entry.is_none();
        self.simultaneous_entry.get_or_insert_with(Default::default);
        opens_group
    }

    /// Ends the group, then emits the entry events it held in the order
    /// they happened.
    pub fn finish_simultaneous_entry(&mut self) {
        let Some(entry) = self.simultaneous_entry.take() else {
            return;
        };
        for event in &entry.events {
            self.emit_event(event);
        }
    }

    /// CR 603.6a: runs `enter`, whose permanents enter the battlefield at
    /// the same time. Inside a group that is already open, they join it.
    pub fn enter_together<T>(&mut self, enter: impl FnOnce(&mut Self) -> T) -> T {
        let opens_group = self.begin_simultaneous_entry();
        let entered = enter(self);
        if opens_group {
            self.finish_simultaneous_entry();
        }
        entered
    }

    /// CR 603.6a, 117.5: every group is finished before a player receives
    /// priority. A group that stays open holds back the events of the
    /// permanents in it, so their enter abilities never trigger. A debug
    /// build stops on one. A release build logs it and finishes the group.
    pub fn close_entry_before_priority(&mut self) {
        if self.simultaneous_entry.is_none() {
            return;
        }
        debug_assert!(false, "{OPEN_GROUP}: {:?}", self.simultaneous_entry);
        self.finish_open_entry_with_error();
    }

    fn finish_open_entry_with_error(&mut self) {
        let held_events = self
            .simultaneous_entry
            .as_ref()
            .map_or(0, |entry| entry.events.len());
        tracing::error!(held_events, "{OPEN_GROUP}");
        self.finish_simultaneous_entry();
    }

    /// CR 707.2: an entering permanent that copies a permanent cannot copy
    /// one that enters at the same time.
    pub fn enters_simultaneously(&self, object_id: ObjectId) -> bool {
        self.simultaneous_entry
            .as_ref()
            .is_some_and(|entry| entry.entered.contains(&object_id))
    }

    /// Holds `event` in the open group when it is part of an entry.
    /// Returns whether it was held.
    pub(super) fn defer_entry_event(&mut self, event: &GameEvent) -> bool {
        let Some(entry) = self.simultaneous_entry.as_mut() else {
            return false;
        };
        let Some(object_id) = SimultaneousEntry::entering_object(event) else {
            return false;
        };
        if !entry.entered.contains(&object_id) {
            entry.entered.push(object_id);
        }
        entry.events.push(event.clone());
        true
    }
}

#[cfg(test)]
#[path = "tests_simultaneous_entry.rs"]
mod tests;
#[cfg(test)]
#[path = "tests_open_entry.rs"]
mod tests_open_entry;
