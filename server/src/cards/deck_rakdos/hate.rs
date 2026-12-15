use super::super::builders::{cost, filter, not, on_battlefield, B, M2};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::CardDefinition;
use crate::game::casting::CastingRules;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![leyline_of_the_void()]
}

/// CR 103.6a, 614.1a: an opponent's cards go to exile instead of their
/// graveyard. Tokens are not cards (CR 111.6), so they still die.
fn leyline_of_the_void() -> CardDefinition {
    let exile_instead = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Graveyard,
        },
        filters: vec![
            TriggerFilter::OwnedBy(TriggerPlayerRef::Opponent),
            TriggerFilter::ObjectMatches(vec![not(filter(ExtendedFilter::Token))]),
        ],
        modification: EventModification::RedirectToZone(ZoneType::Exile),
        is_self_replacement: false,
    };
    CardDefinition {
        name: "Leyline of the Void".into(),
        oracle_id: "f4e32fc1-1b8d-441e-8e76-71f19f98e925".into(),
        mana_cost: Some(cost(&[M2, B, B])),
        colors: vec![Color::Black],
        card_types: vec![crate::game::card::CardType::Enchantment],
        rules_text: "If this card is in your opening hand, you may begin the game with it on the battlefield.\nIf a card would be put into an opponent's graveyard from anywhere, exile it instead.".into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![exile_instead]),
            ..Default::default()
        },
        casting: CastingRules {
            opening_hand_battlefield: true,
            ..Default::default()
        },
        ..Default::default()
    }
}
