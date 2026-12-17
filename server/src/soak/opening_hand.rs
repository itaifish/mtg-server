use std::ops::RangeInclusive;

use crate::game::card::{CardDefinition, CardType};
use crate::game::zone::ZoneType;

const KEEPABLE_LANDS: RangeInclusive<usize> = 2..=5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ManaCount {
    pub(crate) lands: usize,
    pub(crate) mana: usize,
}

impl ManaCount {
    pub(crate) fn of<'a>(hand: impl IntoIterator<Item = &'a CardDefinition>) -> Self {
        let mut count = Self { lands: 0, mana: 0 };
        for card in hand {
            count.lands += usize::from(is_land(card));
            count.mana += usize::from(makes_mana(card));
        }
        count
    }

    fn is_built_on_other_mana(self) -> bool {
        self.lands < self.mana - self.lands
    }

    pub(crate) fn is_keepable(self, deck: ManaCount) -> bool {
        let sources = if deck.is_built_on_other_mana() {
            self.mana
        } else {
            self.lands
        };
        sources >= *KEEPABLE_LANDS.start() && self.lands <= *KEEPABLE_LANDS.end()
    }
}

fn is_land(card: &CardDefinition) -> bool {
    card.card_types.contains(&CardType::Land)
}

/// CR 712.12: a modal double-faced card with a land back face can be
/// played as that land.
fn plays_as_land(card: &CardDefinition) -> bool {
    is_land(card) || (card.modal && card.back_face.as_deref().is_some_and(is_land))
}

fn has_mana_ability(card: &CardDefinition, zone: ZoneType) -> bool {
    card.abilities
        .activated_in(zone)
        .iter()
        .any(|ability| ability.is_mana_ability)
}

/// CR 202.1b: a card with no mana cost, such as Lotus Bloom, has an
/// unpayable cost and is not cast from the hand.
fn is_free_mana(card: &CardDefinition) -> bool {
    let costs_nothing = card
        .mana_cost
        .as_ref()
        .is_some_and(|cost| cost.mana_value() == 0);
    has_mana_ability(card, ZoneType::Hand)
        || (costs_nothing && has_mana_ability(card, ZoneType::Battlefield))
}

fn makes_mana(card: &CardDefinition) -> bool {
    plays_as_land(card) || is_free_mana(card)
}
