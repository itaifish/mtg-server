use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardInstance, PlayerId};
use crate::game::zone::ZoneType;

use super::GameState;

impl GameState {
    /// CR 114.1: an emblem is an object in the command zone with one or
    /// more abilities and no other characteristics. It is not a card.
    pub fn create_emblem(&mut self, controller: &PlayerId, abilities: Vec<StaticAbility>) {
        let id = self.new_object_id();
        let definition = CardDefinition {
            name: EMBLEM_NAME.into(),
            abilities: Abilities {
                static_abilities: [(ZoneType::Battlefield, abilities)].into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut emblem = CardInstance::new(id, controller.clone(), definition);
        emblem.controller = Some(controller.clone());
        emblem.is_emblem = true;
        emblem.zone_timestamp = self.continuous_effects.take_timestamp();
        self.objects.insert(id, emblem);
        self.command.insert(id);
    }
}

pub(crate) const EMBLEM_NAME: &str = "Emblem";
