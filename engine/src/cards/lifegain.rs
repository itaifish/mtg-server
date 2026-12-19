use super::builders::{cost, has_type, on_battlefield, subtypes, M1, W};
use crate::game::ability::{Abilities, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::counter::CounterType;
use crate::game::effect::{Effect, PlayerSpec, TargetSpec, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![soul_warden(), ajanis_pridemate()]
}

fn soul_warden() -> CardDefinition {
    let triggered = on_battlefield(vec![TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![
            TriggerFilter::ObjectMatches(vec![has_type(CardType::Creature)]),
            TriggerFilter::Not(Box::new(TriggerFilter::IsSelf)),
        ],
        effect: Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: "Whenever another creature enters the battlefield, you gain 1 life.".into(),
    }]);
    CardDefinition {
        name: "Soul Warden".into(),
        oracle_id: "f3fad295-1af2-4ecc-8546-b121ad6be27b".into(),
        mana_cost: Some(cost(&[W])),
        colors: vec![Color::White],
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Human", "Cleric"]),
        power: Some(1),
        toughness: Some(1),
        abilities: Abilities {
            triggered,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn ajanis_pridemate() -> CardDefinition {
    let triggered = on_battlefield(vec![TriggeredAbility {
        trigger: TriggerEvent::LifeGained,
        filters: vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
        effect: Effect::AddCounters {
            target: TargetSpec::Source,
            counter: CounterType::plus_one_plus_one(),
            count: Value::Constant(1),
        },
        needs_targets: false,
        target_optional: false,
        description: "Whenever you gain life, put a +1/+1 counter on Ajani's Pridemate.".into(),
    }]);
    CardDefinition {
        name: "Ajani's Pridemate".into(),
        oracle_id: "95e94dea-5ac0-4d6f-adec-ca147aee861f".into(),
        mana_cost: Some(cost(&[M1, W])),
        colors: vec![Color::White],
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Cat", "Soldier"]),
        power: Some(2),
        toughness: Some(2),
        abilities: Abilities {
            triggered,
            ..Default::default()
        },
        ..Default::default()
    }
}
