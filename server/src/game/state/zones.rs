use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::event::GameEvent;
use crate::game::stack::{StackEntry, StackEntryKind};
use crate::game::zone::ZoneType;

use super::GameState;

/// CR 400.1: each player has a library, a hand, and a graveyard.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayerZones {
    /// CR 401: ordered. The top card is the last element.
    pub library: Vec<ObjectId>,
    /// CR 402
    pub hand: BTreeSet<ObjectId>,
    /// CR 404.2: ordered. The top card is the last element.
    pub graveyard: Vec<ObjectId>,
}

impl GameState {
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
    pub fn move_object(&mut self, object_id: ObjectId, to_zone: ZoneType) {
        let from = self.find_zone(object_id).map(|(zone, _)| zone);
        self.remove_from_current_zone(object_id);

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
            ZoneType::Library | ZoneType::Hand | ZoneType::Graveyard => {
                let player_id = self
                    .objects
                    .get(&object_id)
                    .map(|o| o.owner.clone())
                    .expect("object must have an owner");
                let zones = self
                    .player_zones
                    .get_mut(&player_id)
                    .expect("player zones must exist");
                match to_zone {
                    ZoneType::Library => zones.library.push(object_id),
                    ZoneType::Hand => {
                        zones.hand.insert(object_id);
                    }
                    ZoneType::Graveyard => zones.graveyard.push(object_id),
                    _ => unreachable!(),
                }
            }
        }

        let Some(card) = self.objects.get(&object_id) else {
            return;
        };
        let event = GameEvent::ZoneChange {
            object_id,
            from,
            to: to_zone,
            owner: card.owner.clone(),
            controller: card.controller().clone(),
        };
        self.emit_event(&event);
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

    /// TODO: replacement effects (e.g., Rest in Peace exiles instead)
    pub fn send_to_graveyard(&mut self, object_id: ObjectId) {
        self.move_object(object_id, ZoneType::Graveyard);
    }

    /// Only a spell changes zones when it goes on the stack. An ability has
    /// no card to move.
    pub fn push_to_stack(&mut self, entry: StackEntry) {
        if let StackEntryKind::Spell { object_id } = &entry.kind {
            self.remove_from_current_zone(*object_id);
        }
        self.stack.push(entry);
    }

    pub fn battlefield_of_type(&self, card_type: CardType) -> Vec<ObjectId> {
        self.battlefield
            .iter()
            .filter(|id| {
                self.objects
                    .get(id)
                    .map(|c| c.definition.card_types.contains(&card_type))
                    .unwrap_or(false)
            })
            .copied()
            .collect()
    }
}
