use std::collections::BTreeSet;
use std::mem;

use serde::{Deserialize, Serialize};

use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::continuous::while_frozen;
use crate::game::counter::CounterType;
use crate::game::event::GameEvent;
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::zone::ZoneType;

use super::tracking::ZoneStay;
use super::GameState;

/// What a request to move an object did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneMove {
    /// The object is where its replacement effects put it, or it ceased to
    /// exist.
    Moved,
    /// CR 616.1: the object stays where it is until the affected player
    /// chooses which replacement effect applies first. The caller asks
    /// with `ask_zone_change_choice` before it goes on.
    Waiting,
}

/// CR 400.1: each player has a library, a hand, and a graveyard.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerZones {
    /// CR 401: ordered. The top card is the last element.
    pub library: Vec<ObjectId>,
    /// CR 402
    pub hand: BTreeSet<ObjectId>,
    /// CR 404.2: ordered. The top card is the last element.
    pub graveyard: Vec<ObjectId>,
    /// CR 400.1, 100.4: cards outside the game. Wish effects can bring them
    /// into the game.
    #[serde(default)]
    pub sideboard: BTreeSet<ObjectId>,
}

impl GameState {
    /// Moves a card from a player's sideboard to their hand. Returns false
    /// when that player's sideboard does not hold the card.
    pub fn move_sideboard_to_hand(&mut self, player_id: &str, object_id: ObjectId) -> bool {
        let removed = self
            .player_zones
            .get_mut(player_id)
            .is_some_and(|zones| zones.sideboard.remove(&object_id));
        if removed {
            self.move_object(object_id, ZoneType::Hand);
        }
        removed
    }

    /// Returns the zone an object is in, and whose zone it is for a library,
    /// hand, or graveyard.
    pub fn find_zone(&self, object_id: ObjectId) -> Option<(ZoneType, Option<&PlayerId>)> {
        if self.battlefield.contains(&object_id) {
            return Some((ZoneType::Battlefield, None));
        }
        if self.stack.contains(&object_id) {
            return Some((ZoneType::Stack, None));
        }
        if self.exile.contains(&object_id) {
            return Some((ZoneType::Exile, None));
        }
        if self.command.contains(&object_id) {
            return Some((ZoneType::Command, None));
        }
        for (player_id, zones) in &self.player_zones {
            if zones.library.contains(&object_id) {
                return Some((ZoneType::Library, Some(player_id)));
            }
            if zones.hand.contains(&object_id) {
                return Some((ZoneType::Hand, Some(player_id)));
            }
            if zones.graveyard.contains(&object_id) {
                return Some((ZoneType::Graveyard, Some(player_id)));
            }
        }
        None
    }

    /// CR 400.3: an object that goes to a library, hand, or graveyard goes to
    /// the one that belongs to its owner.
    /// CR 400.7: an object that changes zones becomes a new object.
    /// CR 108.4a, 110.2a: it is controlled by its owner, unless it enters the
    /// battlefield. Use `move_onto_battlefield` for that.
    pub fn move_object(&mut self, object_id: ObjectId, to_zone: ZoneType) -> ZoneMove {
        self.move_object_controlled_by(object_id, to_zone, None)
    }

    /// CR 110.2a: the object enters the battlefield under the control of the
    /// player who puts it there.
    pub fn move_onto_battlefield(
        &mut self,
        object_id: ObjectId,
        controller: &PlayerId,
    ) -> ZoneMove {
        self.move_object_controlled_by(object_id, ZoneType::Battlefield, Some(controller))
    }

    fn move_object_controlled_by(
        &mut self,
        object_id: ObjectId,
        to_zone: ZoneType,
        battlefield_controller: Option<&PlayerId>,
    ) -> ZoneMove {
        let from = self.find_zone(object_id).map(|(zone, _)| zone);
        // CR 707.10a: a copy of a spell that leaves the stack ceases to
        // exist, so it reaches no other zone.
        if self
            .objects
            .get(&object_id)
            .is_some_and(|card| card.is_copy)
        {
            self.remove_token(object_id);
            return ZoneMove::Moved;
        }
        // CR 702.34a: a spell cast with flashback is exiled in place of
        // going anywhere else as it leaves the stack.
        let to_zone = if from == Some(ZoneType::Stack) && self.was_cast_with_flashback(object_id) {
            ZoneType::Exile
        } else {
            to_zone
        };
        // CR 614.6
        let Some(to_zone) =
            self.destination_after_replacements(object_id, from, to_zone, battlefield_controller)
        else {
            return ZoneMove::Waiting;
        };
        self.place_object(object_id, from, to_zone, battlefield_controller);
        ZoneMove::Moved
    }

    /// Moves the object to the zone its replacement effects chose.
    pub(crate) fn place_object(
        &mut self,
        object_id: ObjectId,
        from: Option<ZoneType>,
        to_zone: ZoneType,
        battlefield_controller: Option<&PlayerId>,
    ) {
        if from == Some(ZoneType::Battlefield) && to_zone != ZoneType::Battlefield {
            self.record_leaving_battlefield(object_id);
        }
        let left = self.zone_stay(object_id);
        self.remove_from_current_zone(object_id);
        self.insert_into_zone(object_id, to_zone);

        // CR 613.7d
        let timestamp = self.continuous_effects.take_timestamp();
        if let Some(spell) = left.filter(|stay| stay.zone == ZoneType::Stack) {
            if to_zone == ZoneType::Battlefield {
                let permanent = ZoneStay {
                    zone: to_zone,
                    entered_at: timestamp,
                };
                self.shields_follow_spell(object_id, spell, permanent);
            }
        }
        let Some(card) = self.objects.get_mut(&object_id) else {
            return;
        };
        card.zone_timestamp = timestamp;
        card.damaged_by_deathtouch = false;
        // CR 603.10a: a leaves-the-battlefield ability looks back to the
        // controller the object had before it moved.
        let last_controller = card.controller().clone();
        let new_controller = match (to_zone, battlefield_controller) {
            (ZoneType::Battlefield, Some(controller)) => controller.clone(),
            _ => card.owner.clone(),
        };
        card.controller = Some(new_controller.clone());
        if to_zone == ZoneType::Battlefield {
            // CR 306.5b, 310.4b: the new object enters with the counters
            // printed on the card.
            card.loyalty_counters = card.definition.loyalty.unwrap_or(0);
            card.defense_counters = card.definition.defense.unwrap_or(0);
            self.turn_trackers
                .permanents_entered_battlefield
                .insert(object_id, timestamp);
        }
        let event_controller = if to_zone == ZoneType::Battlefield {
            new_controller
        } else {
            last_controller
        };
        let event = GameEvent::ZoneChange {
            object_id,
            from,
            to: to_zone,
            owner: card.owner.clone(),
            controller: event_controller,
        };
        self.record_land_entry(&event);
        self.emit_event(&event);
        if from != Some(to_zone) {
            self.forget_counters(object_id, from == Some(ZoneType::Battlefield));
        }
    }

    /// CR 122.2, 400.7: counters on an object that moves to another zone
    /// cease to exist. The triggers of the move have already looked back at
    /// them. A permanent that left the battlefield keeps a record of them
    /// for its last known information (CR 608.2h).
    fn forget_counters(&mut self, object_id: ObjectId, left_battlefield: bool) {
        let Some(card) = self.objects.get_mut(&object_id) else {
            return;
        };
        let counters = mem::take(&mut card.counters);
        card.left_battlefield_counters = if left_battlefield { counters } else { vec![] };
    }

    /// CR 608.2h: the number of `counter` counters on the object, or on the
    /// permanent it was when it last left the battlefield.
    pub fn last_known_counter_count(&self, object_id: ObjectId, counter: &CounterType) -> u32 {
        let Some(card) = self.objects.get(&object_id) else {
            return 0;
        };
        if self.battlefield.contains(&object_id) {
            return card.counter_count(counter);
        }
        card.left_battlefield_counters
            .iter()
            .find(|entry| entry.counter_type == *counter)
            .map_or(0, |entry| entry.count)
    }

    fn record_leaving_battlefield(&mut self, object_id: ObjectId) {
        self.remove_from_combat(object_id);
        self.toolbox_left_battlefield(object_id);
        if let Some(controller) = self.objects.get(&object_id).map(|card| card.controller()) {
            let controller = controller.clone();
            self.turn_trackers.record_permanent_left(&controller);
        }
        self.turn_trackers
            .permanents_left_battlefield
            .insert(object_id);
        if let Some(card) = self.objects.get(&object_id) {
            self.turn_trackers
                .left_battlefield_at
                .insert(object_id, card.zone_timestamp);
        }
        let was_creature = self
            .effective_card(object_id)
            .is_some_and(|card| card.is_creature());
        if was_creature {
            self.turn_trackers
                .creatures_left_battlefield
                .insert(object_id);
        }
        self.turn_trackers
            .left_battlefield_as_creature
            .insert(object_id, was_creature);
        if let Some(card) = self.objects.get_mut(&object_id) {
            card.reset_to_front_face();
            card.end_copy();
            card.attached_to = None;
            card.is_bestowed = false;
        }
    }

    fn insert_into_zone(&mut self, object_id: ObjectId, to_zone: ZoneType) {
        match to_zone {
            ZoneType::Battlefield => {
                self.battlefield.insert(object_id);
            }
            ZoneType::Stack => {
                panic!("use push_to_stack() instead of move_object for stack")
            }
            ZoneType::Exile => {
                self.exile.insert(object_id);
            }
            ZoneType::Command => {
                self.command.insert(object_id);
            }
            ZoneType::None => {}
            ZoneType::Library => self.owner_zones_mut(object_id).library.push(object_id),
            ZoneType::Hand => {
                self.owner_zones_mut(object_id).hand.insert(object_id);
            }
            ZoneType::Graveyard => self.owner_zones_mut(object_id).graveyard.push(object_id),
        }
    }

    fn owner_zones_mut(&mut self, object_id: ObjectId) -> &mut PlayerZones {
        let player_id = self
            .objects
            .get(&object_id)
            .map(|o| o.owner.clone())
            .expect("object must have an owner");
        self.player_zones
            .get_mut(&player_id)
            .expect("player zones must exist")
    }

    /// CR 704.5d: a token that is not on the battlefield ceases to exist.
    pub fn remove_token(&mut self, object_id: ObjectId) {
        self.remove_from_current_zone(object_id);
        self.objects.remove(&object_id);
    }

    pub(super) fn remove_from_current_zone(&mut self, object_id: ObjectId) {
        self.battlefield.remove(&object_id);
        self.stack.remove(&object_id);
        self.exile.remove(&object_id);
        self.command.remove(&object_id);
        for zones in self.player_zones.values_mut() {
            zones.library.retain(|&id| id != object_id);
            zones.hand.remove(&object_id);
            zones.graveyard.retain(|&id| id != object_id);
        }
    }

    pub fn is_in_hand(&self, player_id: &str, object_id: ObjectId) -> bool {
        self.player_zones
            .get(player_id)
            .map(|z| z.hand.contains(&object_id))
            .unwrap_or(false)
    }

    pub fn send_to_graveyard(&mut self, object_id: ObjectId) -> ZoneMove {
        self.move_object(object_id, ZoneType::Graveyard)
    }

    /// Only a spell changes zones when it goes on the stack. An ability has
    /// no card to move.
    /// CR 110.2, 601.2a: a spell is controlled by the player who cast it.
    /// Returns the id of the entry.
    pub fn push_to_stack(&mut self, mut entry: StackEntry) -> ObjectId {
        if matches!(entry.kind, StackEntryKind::Ability { .. }) {
            entry.id = self.new_object_id();
        }
        entry.target_epochs = self.target_epochs(&entry.targets);
        if let StackEntryKind::Spell { object_id } = &entry.kind {
            self.remove_from_current_zone(*object_id);
            if let Some(card) = self.objects.get_mut(object_id) {
                card.controller = Some(entry.controller.clone());
            }
        }
        let id = entry.id;
        let recorded = entry.source_stay;
        let source_id = entry.source_id();
        self.stack.push(entry);
        // CR 400.7, 113.7a: a spell is the object now on the stack. An
        // ability keeps the object its source was, also when that source
        // left the battlefield as the ability triggered or as a cost.
        let source_stay = recorded.or_else(|| self.stay_as_ability_source(source_id));
        if let Some(entry) = self.stack.entry_mut(id) {
            entry.source_stay = source_stay;
        }
        id
    }

    /// CR 400.7: the zone timestamps of the object targets, in target
    /// order. A player target has none.
    pub(crate) fn target_epochs(&self, targets: &[SpellTarget]) -> Vec<Option<u64>> {
        targets
            .iter()
            .map(|target| match target {
                SpellTarget::Object(object_id) => {
                    self.objects.get(object_id).map(|card| card.zone_timestamp)
                }
                SpellTarget::Player(_) => None,
            })
            .collect()
    }

    pub fn battlefield_of_type(&self, card_type: CardType) -> Vec<ObjectId> {
        while_frozen(self, || {
            self.battlefield
                .iter()
                .filter(|id| {
                    self.effective_card(**id)
                        .is_some_and(|card| card.card_types.contains(&card_type))
                })
                .copied()
                .collect()
        })
    }
}

#[cfg(test)]
mod tests_zone_move;
