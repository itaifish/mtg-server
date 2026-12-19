use crate::game::ability::StaticAbility;
use crate::game::card::ObjectId;
use crate::game::event::{check_filter, EventModification, GameEvent, TriggerEvent, TriggerFilter};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

mod damage;
mod zone_change;

pub use damage::{DamageReplacementId, PendingDamage};
pub use zone_change::{PendingZoneChange, ReplacementId};

/// A replacement effect of a static ability, with the permanent it is on.
struct SourcedReplacement {
    id: ReplacementId,
    source_id: ObjectId,
    applies_to: TriggerEvent,
    filters: Vec<TriggerFilter>,
    modification: EventModification,
    is_self_replacement: bool,
}

impl GameState {
    /// CR 614.12: the replacement effects that change how `object_id`
    /// enters the battlefield. Its abilities are read as it would exist on
    /// the battlefield, so a land that enters as a Mountain under Blood
    /// Moon has none of them.
    pub(crate) fn entry_modifications(&self, object_id: ObjectId) -> Vec<EventModification> {
        let Some(card) = self.objects.get(&object_id) else {
            return vec![];
        };
        let mut modifications: Vec<EventModification> = self
            .effective_card_as_entering(object_id)
            .map(|entering| {
                entering
                    .abilities
                    .static_in(ZoneType::Battlefield)
                    .iter()
                    .filter_map(|ability| match ability {
                        StaticAbility::Replacement {
                            modification,
                            is_self_replacement: true,
                            ..
                        } => Some(modification.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();

        let from = self.find_zone(object_id).map(|(zone, _)| zone);
        let event = GameEvent::ZoneChange {
            object_id,
            from,
            to: ZoneType::Battlefield,
            owner: card.owner.clone(),
            controller: card.controller().clone(),
        };
        modifications.extend(
            self.zone_replacements()
                .into_iter()
                .filter(|replacement| {
                    !replacement.is_self_replacement
                        && watches(&replacement.applies_to, from, ZoneType::Battlefield)
                        && self.replacement_applies(replacement, object_id, &event)
                })
                .map(|replacement| replacement.modification),
        );
        modifications
    }

    /// The replacement effects of the permanents on the battlefield, read
    /// from their characteristics after continuous effects (CR 613), so an
    /// ability granted by another effect counts and a removed one does not.
    fn zone_replacements(&self) -> Vec<SourcedReplacement> {
        if !self.has_printed_replacement() && !self.grants_replacement() {
            return vec![];
        }
        self.effective_permanents()
            .into_iter()
            .flat_map(|(source_id, effective)| {
                effective
                    .abilities
                    .static_in(ZoneType::Battlefield)
                    .iter()
                    .enumerate()
                    .filter_map(|(index, ability)| match ability {
                        StaticAbility::Replacement {
                            applies_to,
                            filters,
                            modification,
                            is_self_replacement,
                        } => Some(SourcedReplacement {
                            id: ReplacementId::Ability { source_id, index },
                            source_id,
                            applies_to: applies_to.clone(),
                            filters: filters.clone(),
                            modification: modification.clone(),
                            is_self_replacement: *is_self_replacement,
                        }),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn has_printed_replacement(&self) -> bool {
        self.battlefield.iter().any(|object_id| {
            self.objects.get(object_id).is_some_and(|card| {
                card.definition
                    .abilities
                    .static_in(ZoneType::Battlefield)
                    .iter()
                    .any(|ability| matches!(ability, StaticAbility::Replacement { .. }))
            })
        })
    }

    fn replacement_applies(
        &self,
        replacement: &SourcedReplacement,
        object_id: ObjectId,
        event: &GameEvent,
    ) -> bool {
        // CR 614.15: a self-replacement effect changes only what happens to
        // its source.
        if replacement.is_self_replacement && replacement.source_id != object_id {
            return false;
        }
        let Some(source) = self.objects.get(&replacement.source_id) else {
            return false;
        };
        replacement.filters.iter().all(|filter| {
            check_filter(
                filter,
                event,
                replacement.source_id,
                source.controller(),
                self,
            )
        })
    }
}

fn watches(applies_to: &TriggerEvent, from: Option<ZoneType>, to: ZoneType) -> bool {
    match applies_to {
        TriggerEvent::EntersZone { zone } => *zone == to,
        TriggerEvent::LeavesZone { zone } => Some(*zone) == from,
        TriggerEvent::ZoneTransition {
            from: watched_from,
            to: watched_to,
        } => Some(*watched_from) == from && *watched_to == to,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_granted;
#[cfg(test)]
mod tests_order;
