use super::super::builders::{chosen, cost, on_battlefield, restricted, M2, U};
use crate::game::ability::{Abilities, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::counter::CounterType;
use crate::game::effect::{Condition, ControllerFilter, Effect, Selector, TargetKind, Value};
use crate::game::event::EventModification;

const EMPOWER_COUNTERS: u32 = 2;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![theorists_sanctum()]
}

fn theorists_sanctum() -> CardDefinition {
    let controls_jace = Condition::ControlPermanent(Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![crate::game::effect::Filter::HasSubtype("Jace".into())],
    });
    let enters_tapped = StaticAbility::Replacement {
        applies_to: crate::game::event::TriggerEvent::EntersZone {
            zone: crate::game::zone::ZoneType::Battlefield,
        },
        filters: vec![crate::game::event::TriggerFilter::IsSelf],
        modification: EventModification::EntersTappedUnless(controls_jace),
        is_self_replacement: true,
    };
    let jace = restricted(
        TargetKind::Creature,
        ControllerFilter::You,
        vec![crate::game::effect::Filter::HasSubtype("Jace".into())],
    );
    let empower = ActivatedAbility::on_stack(
        vec![
            crate::game::ability::AbilityCost::Mana(cost(&[M2, U])),
            crate::game::ability::AbilityCost::TapSelf,
        ],
        Effect::AddCounters {
            target: chosen(0, vec![jace]),
            counter: CounterType::plus_one_plus_one(),
            count: Value::Constant(EMPOWER_COUNTERS),
        },
    );
    CardDefinition {
        name: "Theorist's Sanctum".into(),
        oracle_id: "37513bd8-7303-4ac6-a7a7-224184faf758".into(),
        card_types: vec![CardType::Land],
        subtypes: vec!["Island".into()],
        rules_text: "({T}: Add {U}.)\nAs this land enters, you may behold a Jace. If you don't, this land enters tapped. (To behold a Jace, choose a Jace you control or reveal a Jace card from your hand.)\n{2}{U}, {T}: Empower Jace 2.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![empower]),
            static_abilities: on_battlefield(vec![enters_tapped]),
            ..Default::default()
        },
        ..Default::default()
    }
}
