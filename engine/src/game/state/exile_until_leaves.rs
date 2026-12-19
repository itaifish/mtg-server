use serde::{Deserialize, Serialize};

use crate::game::card::ObjectId;
use crate::game::effect::extended::ObjectEpoch;

use super::GameState;

/// CR 610.3: a card exiled until `source` leaves the battlefield.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedExile {
    pub source: ObjectEpoch,
    pub card: ObjectEpoch,
}

impl GameState {
    /// CR 610.3: records that `card_id`, now in exile, stays there until
    /// `source_id` leaves the battlefield.
    pub(crate) fn link_exile_until_leaves(&mut self, source_id: ObjectId, card_id: ObjectId) {
        let (Some(source), Some(card)) = (self.object_epoch(source_id), self.object_epoch(card_id))
        else {
            return;
        };
        self.exiled_until_leaves.push(LinkedExile { source, card });
    }

    /// CR 610.3: takes the first card whose exile ended because its source
    /// left the battlefield. CR 400.7: a card that left exile since is no
    /// longer the exiled object, so its link is dropped.
    pub(crate) fn take_ended_exile(&mut self) -> Option<ObjectId> {
        loop {
            let index = self
                .exiled_until_leaves
                .iter()
                .position(|link| !self.is_at_epoch(&link.source))?;
            let link = self.exiled_until_leaves.remove(index);
            if self.is_exiled_at_epoch(&link.card) {
                return Some(link.card.object_id);
            }
        }
    }
}
