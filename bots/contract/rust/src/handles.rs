//! Handles for one observing seat. A seat's handles count up in the order it
//! first sees objects, so handle order says nothing the seat did not see.
//! Objects first seen in the same observation get their handles in the order
//! of a public sort key, so the engine's internal order cannot leak, for
//! example the library order of the cards a search reveals.

use std::collections::BTreeMap;

use crate::view::Handle;

/// One object the seat can see now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sighting<E, K> {
    /// The environment's key for the object. It must change when the object
    /// passes through a hidden zone, so the object then gets a new handle.
    /// Among objects with equal `public` keys it breaks ties, so it must not
    /// depend on hidden order such as library position.
    pub engine: E,
    /// What the seat can see about the object, such as zone, controller and
    /// card id.
    pub public: K,
}

#[derive(Debug, Clone)]
pub struct HandleAllocator<E> {
    handles: BTreeMap<E, Handle>,
    next: u32,
}

impl<E: Ord + Clone> Default for HandleAllocator<E> {
    fn default() -> Self {
        Self {
            handles: BTreeMap::new(),
            next: 0,
        }
    }
}

impl<E: Ord + Clone> HandleAllocator<E> {
    /// The handle of every sighting, in the order given. Objects the seat
    /// no longer sees keep their handles, so an object that stays public
    /// keeps its handle across observations.
    pub fn observe<K: Ord>(&mut self, sightings: &[Sighting<E, K>]) -> Vec<Handle> {
        let mut new: Vec<&Sighting<E, K>> = sightings
            .iter()
            .filter(|sighting| !self.handles.contains_key(&sighting.engine))
            .collect();
        new.sort_by(|left, right| {
            left.public
                .cmp(&right.public)
                .then_with(|| left.engine.cmp(&right.engine))
        });
        new.dedup_by(|left, right| left.engine == right.engine);
        for sighting in new {
            self.handles
                .insert(sighting.engine.clone(), Handle(self.next));
            self.next += 1;
        }
        sightings
            .iter()
            .map(|sighting| self.handles[&sighting.engine])
            .collect()
    }

    /// Forgets an object that entered a hidden zone.
    pub fn forget(&mut self, engine: &E) {
        self.handles.remove(engine);
    }
}
