//! The public belief about which list the opponent plays. It starts from the
//! manifest prior and zeroes every list that cannot hold the cards the
//! opponent has revealed. The function takes no game state, so it cannot
//! read the opponent's true list.

use std::collections::BTreeMap;

use crate::ids::{CardId, DeckId};

/// One list the manifest says the opponent may play, with its prior weight
/// and its card counts, main deck and sideboard together.
#[derive(Debug, Clone, PartialEq)]
pub struct ManifestList {
    pub deck: DeckId,
    pub prior: f32,
    pub cards: BTreeMap<CardId, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckBelief {
    pub deck: DeckId,
    pub probability: f32,
}

/// The beliefs over the manifest lists, and `other`, the mass on a list the
/// manifest does not name.
#[derive(Debug, Clone, PartialEq)]
pub struct Posterior {
    pub beliefs: Vec<DeckBelief>,
    pub other: f32,
}

impl Posterior {
    /// The belief when the opponent has revealed `revealed`. Each entry of
    /// `revealed` is one revealed card; tokens are not deck cards and must
    /// not be passed. A list stays possible when it holds at least as many
    /// copies of each card as were revealed. `other_prior` never drops,
    /// because an unnamed list can hold any card. When nothing stays
    /// possible, all the mass goes to `other`.
    pub fn from_revealed(lists: &[ManifestList], other_prior: f32, revealed: &[CardId]) -> Self {
        let mut counts: BTreeMap<CardId, u32> = BTreeMap::new();
        for card in revealed.iter().filter(|card| **card != CardId::UNKNOWN) {
            *counts.entry(*card).or_default() += 1;
        }
        let possible = |list: &ManifestList| {
            counts
                .iter()
                .all(|(card, count)| list.cards.get(card).copied().unwrap_or_default() >= *count)
        };
        let weights: Vec<(DeckId, f32)> = lists
            .iter()
            .map(|list| (list.deck, if possible(list) { list.prior } else { 0.0 }))
            .collect();
        let total = other_prior + weights.iter().map(|(_, weight)| weight).sum::<f32>();
        if total <= 0.0 {
            return Self {
                beliefs: weights
                    .into_iter()
                    .map(|(deck, _)| DeckBelief {
                        deck,
                        probability: 0.0,
                    })
                    .collect(),
                other: 1.0,
            };
        }
        Self {
            beliefs: weights
                .into_iter()
                .map(|(deck, weight)| DeckBelief {
                    deck,
                    probability: weight / total,
                })
                .collect(),
            other: other_prior / total,
        }
    }
}
