//! The handles of one observing seat. The environment syncs them after every
//! engine action, so an object that leaves the seat's sight for a hidden zone
//! loses its handle at once, even when it comes back before the seat next
//! decides.

use std::collections::{BTreeMap, BTreeSet};

use mtg_bots_contract::handles::{HandleAllocator, Sighting};
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::view::Handle;
use mtg_bots_contract::vocab::Seat;
use mtg_engine::game::card::ObjectId;

use crate::view::Visible;

/// The allocator key: the engine object, and how many times it has left
/// the seat's sight. The engine keeps an object's id across zones, so the
/// count is what makes a card that comes back from a hidden zone a new
/// object to the seat.
type Key = (ObjectId, u32);

#[derive(Debug, Clone, Default)]
pub(crate) struct SeatHandles {
    allocator: HandleAllocator<Key>,
    departures: BTreeMap<ObjectId, u32>,
    current: BTreeMap<ObjectId, Handle>,
    /// For each card of the opponent's list, the most copies the seat has
    /// seen at one time. A card seen twice at different times may be one
    /// copy, so the count never adds sightings up.
    revealed: BTreeMap<CardId, u32>,
}

impl SeatHandles {
    fn key(&self, id: ObjectId) -> Key {
        (id, self.departures.get(&id).copied().unwrap_or(0))
    }

    /// Updates the handles to the objects `seat` sees now.
    pub(crate) fn sync(&mut self, visible: &[Visible], seat: Seat) {
        let now: BTreeSet<ObjectId> = visible.iter().map(|object| object.id).collect();
        let gone: Vec<ObjectId> = self
            .current
            .keys()
            .filter(|id| !now.contains(id))
            .copied()
            .collect();
        for id in gone {
            let key = self.key(id);
            self.allocator.forget(&key);
            *self.departures.entry(id).or_default() += 1;
            self.current.remove(&id);
        }
        let sightings: Vec<Sighting<Key, _>> = visible
            .iter()
            .map(|object| Sighting {
                engine: self.key(object.id),
                public: object.public_key(),
            })
            .collect();
        let handles = self.allocator.observe(&sightings);
        self.current = visible
            .iter()
            .map(|object| object.id)
            .zip(handles)
            .collect();
        let mut at_once: BTreeMap<CardId, u32> = BTreeMap::new();
        for object in visible
            .iter()
            .filter(|object| object.reveals_opponent_list(seat))
        {
            *at_once.entry(object.card).or_default() += 1;
        }
        for (card, count) in at_once {
            let most = self.revealed.entry(card).or_default();
            *most = (*most).max(count);
        }
    }

    pub(crate) fn handle(&self, id: ObjectId) -> Option<Handle> {
        self.current.get(&id).copied()
    }

    /// One entry per revealed copy, as `Posterior::from_revealed` reads them.
    pub(crate) fn revealed(&self) -> Vec<CardId> {
        self.revealed
            .iter()
            .flat_map(|(card, count)| std::iter::repeat_n(*card, *count as usize))
            .collect()
    }
}
