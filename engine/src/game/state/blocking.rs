use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;

use super::GameState;

/// CR 702.111b
pub const MENACE_MINIMUM_BLOCKERS: usize = 2;
/// CR 509.1a: with no restriction, one creature can block an attacker.
const ONE_BLOCKER: usize = 1;
/// CR 122.1d
const ONE_STUN_COUNTER: u32 = 1;

impl GameState {
    /// CR 702.111b, 509.1b: the fewest creatures that can block the
    /// attacker together.
    pub fn minimum_blockers(&self, attacker_id: ObjectId) -> usize {
        let Some(attacker) = self.effective_card(attacker_id) else {
            return ONE_BLOCKER;
        };
        attacker
            .keywords
            .keys()
            .map(|keyword| match keyword {
                Keyword::Menace => MENACE_MINIMUM_BLOCKERS,
                Keyword::BlockedOnlyByAtLeast(count) => *count as usize,
                _ => ONE_BLOCKER,
            })
            .max()
            .unwrap_or(ONE_BLOCKER)
    }

    /// CR 702.14c: a creature with landwalk can't be blocked as long as the
    /// defending player controls a land with that land type.
    pub fn landwalk_evades(&self, attacker_id: ObjectId, defender: &str) -> bool {
        let Some(attacker) = self.effective_card(attacker_id) else {
            return false;
        };
        attacker.keywords.keys().any(|keyword| {
            let Keyword::Landwalk(land_type) = keyword else {
                return false;
            };
            self.battlefield.iter().any(|object_id| {
                self.objects
                    .get(object_id)
                    .is_some_and(|card| card.controller() == defender)
                    && self
                        .effective_card(*object_id)
                        .is_some_and(|land| land.subtypes.contains(land_type))
            })
        })
    }

    /// CR 122.1d: a permanent with a stun counter that would become
    /// untapped loses one stun counter instead.
    pub fn untap_permanent(&mut self, object_id: ObjectId) {
        let Some(card) = self.objects.get_mut(&object_id) else {
            return;
        };
        if card.tapped && card.remove_counters(&CounterType::Stun, ONE_STUN_COUNTER) > 0 {
            return;
        }
        card.tapped = false;
    }
}
