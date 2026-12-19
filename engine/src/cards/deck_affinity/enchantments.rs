use super::super::builders::{
    card, card_type, cost, filter, not, on_battlefield, triggered, M1, R,
};
use super::tokens::munitions;
use crate::game::ability::Abilities;
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::{Effect, PlayerSpec, TokenSource, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

pub(super) fn weapons_manufacturing() -> CardDefinition {
    let munitions_on_artifact = triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![
                card_type(CardType::Artifact),
                not(filter(ExtendedFilter::Token)),
            ]),
        ],
        Effect::CreateToken {
            token: TokenSource::Defined(Box::new(munitions())),
            count: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
        "Whenever a nontoken artifact you control enters, create a colorless artifact token named Munitions with \"When this token leaves the battlefield, it deals 2 damage to any target.\"",
    );
    CardDefinition {
        rules_text: "Whenever a nontoken artifact you control enters, create a colorless artifact token named Munitions with \"When this token leaves the battlefield, it deals 2 damage to any target.\"".into(),
        colors: vec![Color::Red],
        abilities: Abilities {
            triggered: on_battlefield(vec![munitions_on_artifact]),
            ..Default::default()
        },
        ..card(
            CardType::Enchantment,
            "Weapons Manufacturing",
            "e48a8160-cffe-4e00-a3e9-a59d7fc7b3a2",
            cost(&[M1, R]),
        )
    }
}
