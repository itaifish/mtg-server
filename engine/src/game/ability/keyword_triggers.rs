use std::collections::BTreeMap;

use super::TriggeredAbility;
use crate::game::card::CardType;
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ObjectRef};
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{Filter, TargetSpec};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::zone::ZoneType;

const PROWESS: &str = "Prowess";
const PROWESS_BONUS: i32 = 1;
const UNDYING: &str = "Undying";

/// The triggered abilities that keywords stand for.
/// - CR 702.21a: each instance of ward is "Whenever this permanent becomes
///   the target of a spell or ability an opponent controls, counter it
///   unless that player pays [cost]."
/// - CR 702.108a: each instance of prowess is "Whenever you cast a
///   noncreature spell, this creature gets +1/+1 until end of turn."
///   CR 702.108b: each instance triggers separately.
/// - CR 702.93a: undying is "When this permanent is put into a graveyard
///   from the battlefield, if it had no +1/+1 counters on it, return it to
///   the battlefield under its owner's control with a +1/+1 counter on it."
pub fn keyword_triggers(keywords: &BTreeMap<Keyword, u32>) -> Vec<TriggeredAbility> {
    keywords
        .iter()
        .filter(|(_, instances)| **instances > 0)
        .flat_map(|(keyword, instances)| {
            let ability = match keyword {
                Keyword::Ward(cost) => Some(ward(*cost)),
                Keyword::Prowess => Some(prowess()),
                Keyword::Undying => Some(undying()),
                _ => None,
            };
            ability
                .into_iter()
                .flat_map(move |ability| (0..*instances).map(move |_| ability.clone()))
        })
        .collect()
}

/// "Whenever you cast a noncreature spell".
pub fn noncreature_spell_cast() -> Vec<TriggerFilter> {
    let creature = Filter::Extended(ExtendedFilter::CardType(CardType::Creature));
    vec![
        TriggerFilter::ControlledBy(TriggerPlayerRef::You),
        TriggerFilter::ObjectMatches(vec![Filter::Extended(ExtendedFilter::Not(Box::new(
            creature,
        )))]),
    ]
}

/// "This creature gets +N/+M until end of turn."
pub fn source_gets_until_end_of_turn(power: i32, toughness: i32) -> ExtendedEffect {
    ExtendedEffect::Continuous {
        target: TargetSpec::Source,
        layer: Layer::PowerToughnessC,
        modification: Modification::ModifyPT { power, toughness },
        duration: Duration::UntilEndOfTurn,
    }
}

fn prowess() -> TriggeredAbility {
    TriggeredAbility {
        trigger: TriggerEvent::SpellCast,
        filters: noncreature_spell_cast(),
        effect: source_gets_until_end_of_turn(PROWESS_BONUS, PROWESS_BONUS).into(),
        needs_targets: false,
        target_optional: false,
        description: PROWESS.into(),
    }
}

fn undying() -> TriggeredAbility {
    TriggeredAbility {
        trigger: TriggerEvent::ZoneTransition {
            from: ZoneType::Battlefield,
            to: ZoneType::Graveyard,
        },
        filters: vec![
            TriggerFilter::IsSelf,
            TriggerFilter::Not(Box::new(TriggerFilter::SourceHasCounter(
                CounterType::plus_one_plus_one(),
            ))),
        ],
        effect: ToolboxEffect::ReturnSourceFromGraveyard {
            counter: Some(CounterType::plus_one_plus_one()),
            epoch: None,
        }
        .into(),
        needs_targets: false,
        target_optional: false,
        description: UNDYING.into(),
    }
}

fn ward(generic: u32) -> TriggeredAbility {
    let cost = ManaCost {
        symbols: vec![ManaSymbol::Generic(generic)],
    };
    TriggeredAbility {
        trigger: TriggerEvent::BecomesTarget,
        filters: vec![TriggerFilter::ControlledBy(TriggerPlayerRef::Opponent)],
        effect: ExtendedEffect::CounterUnlessPays {
            entry: ObjectRef::EventObject,
            cost: cost.clone(),
        }
        .into(),
        needs_targets: false,
        target_optional: false,
        description: format!("Ward {cost}"),
    }
}
