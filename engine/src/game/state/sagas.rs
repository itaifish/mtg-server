use crate::game::card::ObjectId;
use crate::game::continuous::while_frozen;
use crate::game::counter::CounterType;
use crate::game::event::{GameEvent, TriggerEvent};
use crate::game::stack::StackEntryKind;
use crate::game::zone::ZoneType;

use super::GameState;

/// CR 714.1: the subtype of a Saga.
pub const SAGA_SUBTYPE: &str = "Saga";
const LORE_COUNTER: &str = "lore";
/// CR 714.3a, 714.3b: one lore counter as the Saga enters and in each of
/// its controller's precombat main phases.
pub const LORE_PER_STEP: u32 = 1;
/// CR 714.2d: the final chapter number of a Saga with no chapter ability.
const NO_CHAPTERS: u32 = 0;

/// CR 714.2a: the counter that tracks a Saga's chapters.
pub fn lore_counter() -> CounterType {
    CounterType::Named(LORE_COUNTER.into())
}

impl GameState {
    pub fn is_saga(&self, object_id: ObjectId) -> bool {
        self.effective_card(object_id)
            .is_some_and(|card| card.subtypes.iter().any(|subtype| subtype == SAGA_SUBTYPE))
    }

    /// CR 714.2b: puts lore counters on a Saga. Its chapter abilities whose
    /// numbers the count reaches trigger.
    pub fn add_lore_counters(&mut self, object_id: ObjectId, amount: u32) {
        let Some(card) = self.objects.get_mut(&object_id) else {
            return;
        };
        let before = card.counter_count(&lore_counter());
        card.add_counters(lore_counter(), amount);
        self.emit_event(&GameEvent::LoreCountersAdded {
            object_id,
            before,
            after: before + amount,
        });
    }

    /// CR 714.3b: as the precombat main phase begins, the active player puts
    /// a lore counter on each Saga they control with a chapter ability.
    pub(crate) fn add_precombat_lore_counters(&mut self) {
        let active = self.active_player().id.clone();
        let sagas: Vec<ObjectId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|object_id| {
                self.objects
                    .get(object_id)
                    .is_some_and(|card| *card.controller() == active)
                    && self.is_saga(*object_id)
                    && self.final_chapter(*object_id) > NO_CHAPTERS
            })
            .collect();
        for saga in sagas {
            self.add_lore_counters(saga, LORE_PER_STEP);
        }
    }

    /// CR 714.2d: the greatest chapter number among the Saga's chapter
    /// abilities, or 0 when it has none.
    fn final_chapter(&self, object_id: ObjectId) -> u32 {
        self.effective_card(object_id)
            .map(|card| {
                card.abilities
                    .triggered_in(ZoneType::Battlefield)
                    .iter()
                    .filter_map(|ability| match ability.trigger {
                        TriggerEvent::Chapter(chapter) => Some(chapter),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(NO_CHAPTERS)
            })
            .unwrap_or(NO_CHAPTERS)
    }

    /// CR 714.4: whether a chapter ability of the Saga has triggered and
    /// not yet left the stack. A Saga's triggered abilities are its
    /// chapter abilities.
    fn has_chapter_waiting(&self, object_id: ObjectId) -> bool {
        self.pending_triggers
            .iter()
            .any(|trigger| trigger.source_id == object_id)
            || self.stack.entries().iter().any(|entry| {
                matches!(
                    entry.kind,
                    StackEntryKind::Ability { source_id, triggered: true, .. }
                        if source_id == object_id
                )
            })
    }

    /// CR 714.4: a Saga with a chapter ability whose lore counters reach its
    /// final chapter number is sacrificed once no chapter ability of it
    /// waits to resolve. A Saga that lost its chapter abilities, such as
    /// Urza's Saga under Blood Moon, stays. Returns whether one was.
    pub(crate) fn sacrifice_finished_sagas(&mut self) -> bool {
        let finished = while_frozen(self, || self.finished_sagas());
        for saga in &finished {
            self.sacrifice_by_controller(*saga);
        }
        !finished.is_empty()
    }

    fn finished_sagas(&self) -> Vec<ObjectId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|object_id| {
                let final_chapter = self.final_chapter(*object_id);
                self.is_saga(*object_id)
                    && final_chapter > NO_CHAPTERS
                    && self
                        .objects
                        .get(object_id)
                        .is_some_and(|card| card.counter_count(&lore_counter()) >= final_chapter)
                    && !self.has_chapter_waiting(*object_id)
            })
            .collect()
    }
}
