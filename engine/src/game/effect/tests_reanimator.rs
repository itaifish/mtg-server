use super::reanimator::CARD_TYPES_IN_ORDER;
use crate::game::card::CardType;

/// A new card type fails to compile here until the list is checked.
fn is_listed(card_type: CardType) -> bool {
    match card_type {
        CardType::Artifact
        | CardType::Battle
        | CardType::Creature
        | CardType::Enchantment
        | CardType::Instant
        | CardType::Land
        | CardType::Planeswalker
        | CardType::Sorcery
        | CardType::Tribal => CARD_TYPES_IN_ORDER.contains(&card_type),
    }
}

#[test]
fn atraxa_offers_every_card_type_once() {
    let every = [
        CardType::Artifact,
        CardType::Battle,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Instant,
        CardType::Land,
        CardType::Planeswalker,
        CardType::Sorcery,
        CardType::Tribal,
    ];
    assert!(every.into_iter().all(is_listed));
    assert_eq!(CARD_TYPES_IN_ORDER.len(), every.len());
}
