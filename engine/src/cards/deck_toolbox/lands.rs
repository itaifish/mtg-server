use super::super::builders::{on_battlefield, triggered};
use super::texts::{CITY_OF_BRASS_ID, CITY_OF_BRASS_TEXT};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{PlayerSpec, Value};
use crate::game::event::TriggerEvent;

const CITY_DAMAGE: u32 = 1;
const CITY_TRIGGER: &str = "Whenever this land becomes tapped, it deals 1 damage to you.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![city_of_brass()]
}

/// CR 603.2e: the ability triggers when the land becomes tapped for any
/// reason, not only for mana.
fn city_of_brass() -> CardDefinition {
    let damage = triggered(
        TriggerEvent::BecomesTapped,
        vec![],
        ExtendedEffect::DamagePlayers {
            amount: Value::Constant(CITY_DAMAGE),
            player: PlayerSpec::Controller,
        }
        .into(),
        CITY_TRIGGER,
    );
    CardDefinition {
        name: "City of Brass".into(),
        oracle_id: CITY_OF_BRASS_ID.into(),
        card_types: vec![CardType::Land],
        rules_text: CITY_OF_BRASS_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(ActivatedAbility::mana_of_any_color(&[AbilityCost::TapSelf])),
            triggered: on_battlefield(vec![damage]),
            ..Default::default()
        },
        ..Default::default()
    }
}
