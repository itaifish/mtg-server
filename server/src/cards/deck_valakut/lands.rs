use super::super::builders::{
    any_target, card_type, chosen, cost, on_battlefield, subtypes, FIRST_TARGET, M2,
};
use super::super::deck_rakdos::cycling;
use super::texts::{SHELTERED_THICKET_ID, SHELTERED_THICKET_TEXT, VALAKUT_ID, VALAKUT_TEXT};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility, FOREST, MOUNTAIN,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::{ExtendedCondition, ExtendedEffect};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::ManaType;
use crate::game::zone::ZoneType;

/// "At least five other Mountains", so six with the Mountain that entered.
const VALAKUT_MOUNTAINS: u32 = 6;
const VALAKUT_DAMAGE: u32 = 3;
const ONE: u32 = 1;
const VALAKUT_TRIGGER: &str = "Whenever a Mountain you control enters, if you control at least five other Mountains, you may have this land deal 3 damage to any target.";
const VALAKUT_MAY: &str = "Have this land deal 3 damage to any target";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![valakut(), sheltered_thicket()]
}

/// CR 614.1d: "This land enters tapped."
fn enters_tapped() -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersTapped,
        is_self_replacement: true,
    }
}

/// CR 603.4: the intervening "if" is checked as the ability triggers and
/// again as it resolves.
fn valakut() -> CardDefinition {
    let mountains = Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![Filter::HasSubtype(MOUNTAIN.into())],
    };
    let damage = TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![
                card_type(CardType::Land),
                Filter::HasSubtype(MOUNTAIN.into()),
            ]),
            TriggerFilter::InterveningIf(Condition::Extended(ExtendedCondition::ControlsAtLeast {
                selector: mountains,
                count: VALAKUT_MOUNTAINS,
            })),
        ],
        effect: ExtendedEffect::May {
            effect: Effect::DealDamage {
                amount: Value::Constant(VALAKUT_DAMAGE),
                target: chosen(FIRST_TARGET, any_target()),
            },
            description: VALAKUT_MAY.into(),
        }
        .into(),
        needs_targets: true,
        target_optional: false,
        description: VALAKUT_TRIGGER.into(),
    };
    CardDefinition {
        name: "Valakut, the Molten Pinnacle".into(),
        oracle_id: VALAKUT_ID.into(),
        card_types: vec![CardType::Land],
        rules_text: VALAKUT_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Red)]),
            triggered: on_battlefield(vec![damage]),
            static_abilities: on_battlefield(vec![enters_tapped()]),
        },
        ..Default::default()
    }
}

/// CR 305.6: the basic land types supply the mana abilities.
fn sheltered_thicket() -> CardDefinition {
    let draw = Effect::DrawCards {
        count: Value::Constant(ONE),
        player: PlayerSpec::Controller,
    };
    CardDefinition {
        name: "Sheltered Thicket".into(),
        oracle_id: SHELTERED_THICKET_ID.into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&[MOUNTAIN, FOREST]),
        rules_text: SHELTERED_THICKET_TEXT.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![enters_tapped()]),
            ..cycling(AbilityCost::Mana(cost(&[M2])), draw)
        },
        ..Default::default()
    }
}
