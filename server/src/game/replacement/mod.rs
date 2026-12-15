use crate::game::ability::StaticAbility;
use crate::game::card::ObjectId;
use crate::game::event::{check_filter, EventModification, GameEvent, TriggerEvent, TriggerFilter};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

/// A replacement effect of a static ability, with the permanent it is on.
struct SourcedReplacement {
    source_id: ObjectId,
    applies_to: TriggerEvent,
    filters: Vec<TriggerFilter>,
    modification: EventModification,
    is_self_replacement: bool,
}

impl GameState {
    /// CR 614.1a, 614.6: the zone an object goes to after the replacement
    /// effects that watch this zone change. The replaced event never
    /// happens, so nothing triggers on it.
    /// - CR 614.15, 616.1a: a self-replacement effect applies first.
    /// - CR 614.5: one effect applies once, and the new destination is not
    ///   replaced again.
    ///
    /// Every effect here sends the object to one zone, so the choice of
    /// CR 616.1 between two effects of other objects changes nothing yet.
    pub(crate) fn replaced_destination(
        &self,
        object_id: ObjectId,
        from: Option<ZoneType>,
        to: ZoneType,
    ) -> ZoneType {
        if from == Some(to) {
            return to;
        }
        let Some(card) = self.objects.get(&object_id) else {
            return to;
        };
        let dies = from == Some(ZoneType::Battlefield) && to == ZoneType::Graveyard;
        if dies && self.is_exiled_instead_of_dying(object_id) {
            return ZoneType::Exile;
        }

        let event = GameEvent::ZoneChange {
            object_id,
            from,
            to,
            owner: card.owner.clone(),
            controller: card.controller().clone(),
        };
        let mut replacements = self.zone_replacements();
        replacements.sort_by_key(|replacement| !replacement.is_self_replacement);
        replacements
            .iter()
            .filter(|replacement| watches(&replacement.applies_to, from, to))
            .filter(|replacement| self.replacement_applies(replacement, object_id, &event))
            .find_map(|replacement| match &replacement.modification {
                EventModification::RedirectToZone(zone) => Some(*zone),
                _ => None,
            })
            .unwrap_or(to)
    }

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
    /// after continuous effects (CR 613).
    fn zone_replacements(&self) -> Vec<SourcedReplacement> {
        let is_replacement =
            |ability: &StaticAbility| matches!(ability, StaticAbility::Replacement { .. });
        self.battlefield
            .iter()
            .filter(|source_id| {
                self.objects.get(source_id).is_some_and(|source| {
                    source
                        .definition
                        .abilities
                        .static_in(ZoneType::Battlefield)
                        .iter()
                        .any(is_replacement)
                })
            })
            .filter_map(|source_id| Some((*source_id, self.effective_card(*source_id)?)))
            .flat_map(|(source_id, effective)| {
                effective
                    .abilities
                    .static_in(ZoneType::Battlefield)
                    .iter()
                    .filter_map(|ability| match ability {
                        StaticAbility::Replacement {
                            applies_to,
                            filters,
                            modification,
                            is_self_replacement,
                        } => Some(SourcedReplacement {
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
