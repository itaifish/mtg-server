use serde::{Deserialize, Serialize};

use super::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

/// CR 604.1, 611.3: a static ability whose effect changes the
/// characteristics of objects, such as "Creatures you control get +1/+1".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaticContinuous {
    pub layer: Layer,
    /// `Source` or `Filter`. CR 611.3a: the set of affected objects is not
    /// fixed.
    pub affected: AffectedSelector,
    pub modification: Modification,
    /// CR 604.1: a condition the source must meet for the ability to
    /// function.
    #[serde(default)]
    pub condition: Option<StaticCondition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StaticCondition {
    SourceCounterAtLeast { counter: CounterType, count: u32 },
}

impl From<StaticContinuous> for StaticAbility {
    fn from(ability: StaticContinuous) -> Self {
        Self::Continuous(ability)
    }
}

pub(super) fn has_static_continuous(abilities: &Abilities) -> bool {
    abilities
        .static_in(ZoneType::Battlefield)
        .iter()
        .any(|ability| matches!(ability, StaticAbility::Continuous(_)))
}

impl GameState {
    /// CR 611.3: the continuous effects of the static abilities printed on
    /// the permanents on the battlefield. They exist only while their
    /// source is there.
    /// CR 613.7a: each has the timestamp of its source.
    pub(super) fn static_effects(&self) -> Vec<ContinuousEffect> {
        self.battlefield
            .iter()
            .filter_map(|source_id| self.objects.get(source_id))
            .flat_map(|source| {
                source
                    .definition
                    .abilities
                    .static_in(ZoneType::Battlefield)
                    .iter()
                    .filter_map(|ability| match ability {
                        StaticAbility::Continuous(ability)
                            if condition_holds(self, source.id, &ability.condition) =>
                        {
                            Some(ContinuousEffect {
                                timestamp: source.zone_timestamp,
                                ..ContinuousEffect::new(
                                    source.id,
                                    ability.layer,
                                    Duration::WhileSourceOnBattlefield,
                                    ability.affected.clone(),
                                    ability.modification.clone(),
                                )
                            })
                        }
                        _ => None,
                    })
            })
            .collect()
    }
}

fn condition_holds(
    state: &GameState,
    source_id: ObjectId,
    condition: &Option<StaticCondition>,
) -> bool {
    match condition {
        None => true,
        Some(StaticCondition::SourceCounterAtLeast { counter, count }) => state
            .objects
            .get(&source_id)
            .is_some_and(|source| source.counter_count(counter) >= *count),
    }
}
