use std::collections::BTreeSet;

use crate::game::card::{CardType, ObjectId};
use crate::game::casting::ExileRequirement;

use super::GameState;

impl GameState {
    /// The number of card types among cards in the player's graveyard, as
    /// delirium counts them (CR 207.2c). CR 205.2a: a card with two card
    /// types adds both.
    pub fn card_types_in_graveyard(&self, player_id: &str) -> u32 {
        let types: BTreeSet<u8> = self
            .graveyard_cards(player_id)
            .flat_map(|card_types| card_types.iter().map(|card_type| *card_type as u8))
            .collect();
        u32::try_from(types.len()).unwrap_or(u32::MAX)
    }

    pub fn graveyard_size(&self, player_id: &str) -> u32 {
        let count = self
            .player_zones
            .get(player_id)
            .map_or(0, |zones| zones.graveyard.len());
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// Revolt (CR 207.2c).
    pub fn permanent_left_battlefield_this_turn(&self, player_id: &str) -> bool {
        self.turn_trackers
            .permanents_left_under
            .get(player_id)
            .is_some_and(|count| *count > 0)
    }

    /// Whether the player controls a permanent with one of `subtypes`.
    pub fn controls_subtype(&self, player_id: &str, subtypes: &[&str]) -> bool {
        self.battlefield.iter().any(|object_id| {
            self.objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
                && self.effective_card(*object_id).is_some_and(|card| {
                    card.subtypes
                        .iter()
                        .any(|subtype| subtypes.contains(&subtype.as_str()))
                })
        })
    }

    pub fn opponents_who_lost_life_this_turn(&self, player_id: &str) -> u32 {
        let count = self
            .living_turn_order
            .iter()
            .filter(|opponent| opponent.as_str() != player_id)
            .filter(|opponent| {
                self.turn_trackers
                    .life_lost
                    .get(opponent.as_str())
                    .is_some_and(|lost| *lost > 0)
            })
            .count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    fn graveyard_cards(&self, player_id: &str) -> impl Iterator<Item = &[CardType]> {
        self.player_zones
            .get(player_id)
            .into_iter()
            .flat_map(|zones| zones.graveyard.iter())
            .filter_map(|object_id| self.objects.get(object_id))
            .map(|card| card.definition.card_types.as_slice())
    }
}

impl GameState {
    /// CR 702.138a, 701.59a: whether exactly these cards pay a cost that
    /// exiles cards from a graveyard.
    pub fn exile_requirement_met(&self, cards: &[ObjectId], requirement: ExileRequirement) -> bool {
        match requirement {
            ExileRequirement::Count(count) => cards.len() == count as usize,
            ExileRequirement::UpTo(count) => cards.len() <= count as usize,
            ExileRequirement::CardTypes(_) | ExileRequirement::TotalManaValue(_) => {
                self.exile_requirement_met_by_some(cards, requirement)
            }
        }
    }

    /// Whether some of these cards can pay the cost.
    pub fn exile_requirement_met_by_some(
        &self,
        cards: &[ObjectId],
        requirement: ExileRequirement,
    ) -> bool {
        match requirement {
            ExileRequirement::Count(count) => cards.len() >= count as usize,
            ExileRequirement::UpTo(_) => true,
            ExileRequirement::CardTypes(count) => {
                let types: BTreeSet<u8> = cards
                    .iter()
                    .filter_map(|object_id| self.objects.get(object_id))
                    .flat_map(|card| card.definition.card_types.iter())
                    .map(|card_type| *card_type as u8)
                    .collect();
                types.len() >= count as usize
            }
            ExileRequirement::TotalManaValue(amount) => {
                let total: u32 = cards
                    .iter()
                    .map(|object_id| self.mana_value(*object_id))
                    .sum();
                total >= amount
            }
        }
    }
}
