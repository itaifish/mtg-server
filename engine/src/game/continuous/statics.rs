use serde::{Deserialize, Serialize};

use super::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::mana::Color;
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
    SourceCounterAtLeast {
        counter: CounterType,
        count: u32,
    },
    /// CR 301.5, 303.4: the source is attached to a permanent.
    SourceIsAttached,
    /// Every condition holds.
    All(Vec<StaticCondition>),
    /// CR 122: the source has at least one of these counters.
    SourceHasCounter(CounterType),
    /// CR 102.1: the controller of the source is the active player.
    DuringYourTurn,
    /// At least this many card types among cards in the graveyard of the
    /// source's controller, such as delirium's four (CR 207.2c).
    CardTypesInGraveyardAtLeast(u32),
    /// CR 406.1: fewer than this many cards are in exile.
    CardsInExileFewerThan(u32),
    /// CR 700.5: the devotion of the source's controller to `colors` is
    /// less than `count`.
    DevotionBelow {
        colors: Vec<Color>,
        count: u32,
    },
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
            .chain(self.command.iter())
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
        Some(StaticCondition::SourceIsAttached) => state
            .objects
            .get(&source_id)
            .is_some_and(|source| source.attached_to.is_some()),
        Some(StaticCondition::All(conditions)) => conditions
            .iter()
            .all(|condition| condition_holds(state, source_id, &Some(condition.clone()))),
        Some(StaticCondition::SourceHasCounter(counter)) => {
            state.objects.get(&source_id).is_some_and(|source| {
                if *counter == CounterType::Loyalty {
                    source.total_loyalty() > 0
                } else {
                    source.counter_count(counter) > 0
                }
            })
        }
        Some(StaticCondition::DuringYourTurn) => state
            .objects
            .get(&source_id)
            .is_some_and(|source| source.controller() == &state.active_player().id),
        Some(StaticCondition::CardTypesInGraveyardAtLeast(count)) => state
            .objects
            .get(&source_id)
            .is_some_and(|source| state.card_types_in_graveyard(source.controller()) >= *count),
        Some(StaticCondition::DevotionBelow { colors, count }) => state
            .objects
            .get(&source_id)
            .is_some_and(|source| state.devotion(source.controller(), colors) < *count),
        Some(StaticCondition::CardsInExileFewerThan(count)) => {
            state.exile.len() < usize::try_from(*count).unwrap_or(usize::MAX)
        }
    }
}
