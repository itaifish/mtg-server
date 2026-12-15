use std::collections::BTreeMap;

use crate::game::card::{CardInstance, ObjectId};
use crate::game::event::{trigger_matches, GameEvent, PendingTrigger};
use crate::game::zone::ZoneType;

use super::GameState;

impl GameState {
    /// CR 603.2: every triggered ability that matches `event` triggers. The
    /// abilities wait in `pending_triggers` until a player would receive
    /// priority.
    pub fn emit_event(&mut self, event: &GameEvent) {
        self.log_event(event);

        let mut new_triggers = vec![];

        for source_id in &self.battlefield {
            if let Some(card) = self.objects.get(source_id) {
                new_triggers.extend(matching_triggers(
                    *source_id,
                    card,
                    ZoneType::Battlefield,
                    card.controller(),
                    event,
                    &self.objects,
                ));
            }
        }

        for (player_id, zones) in &self.player_zones {
            for source_id in &zones.graveyard {
                if let Some(card) = self.objects.get(source_id) {
                    new_triggers.extend(matching_triggers(
                        *source_id,
                        card,
                        ZoneType::Graveyard,
                        player_id,
                        event,
                        &self.objects,
                    ));
                }
            }
        }

        self.pending_triggers.extend(new_triggers);
    }
}

/// The abilities of `card` that function in `zone` and trigger on `event`.
fn matching_triggers<'a>(
    source_id: ObjectId,
    card: &'a CardInstance,
    zone: ZoneType,
    controller: &'a str,
    event: &'a GameEvent,
    objects: &'a BTreeMap<ObjectId, CardInstance>,
) -> impl Iterator<Item = PendingTrigger> + 'a {
    card.definition
        .abilities
        .triggered_in(zone)
        .iter()
        .filter(move |trigger| trigger_matches(trigger, event, source_id, controller, objects))
        .map(move |trigger| PendingTrigger {
            source_id,
            controller: controller.to_string(),
            effect: trigger.effect.clone(),
            needs_targets: trigger.needs_targets,
            description: trigger.description.clone(),
        })
}
