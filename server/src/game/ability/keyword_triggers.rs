use std::collections::BTreeMap;

use super::TriggeredAbility;
use crate::game::effect::extended::{ExtendedEffect, ObjectRef};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaCost, ManaSymbol};

/// CR 702.21a: the triggered ability that each instance of ward stands for:
/// "Whenever this permanent becomes the target of a spell or ability an
/// opponent controls, counter it unless that player pays [cost]."
pub fn keyword_triggers(keywords: &BTreeMap<Keyword, u32>) -> Vec<TriggeredAbility> {
    keywords
        .iter()
        .filter(|(_, instances)| **instances > 0)
        .filter_map(|(keyword, instances)| match keyword {
            Keyword::Ward(cost) => Some((*cost, *instances)),
            _ => None,
        })
        .flat_map(|(cost, instances)| (0..instances).map(move |_| ward(cost)))
        .collect()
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
