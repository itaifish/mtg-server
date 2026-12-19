use std::collections::HashMap;

use super::{GameState, GameStatus, Player};
use crate::cards::card_by_name;
use crate::game::ability::{Abilities, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::zone::ZoneType;

const TEST_RNG_SEED: u64 = 42;
const WATCHER_DESCRIPTION: &str = "watcher trigger";

pub fn two_player_game() -> GameState {
    let mut state = GameState::new(
        "game1",
        "Test Game",
        vec![Player::new("alice", "Alice"), Player::new("bob", "Bob")],
        TEST_RNG_SEED,
    );
    state.status = GameStatus::InProgress;
    state.turn_number = 1;
    state
}

fn new_card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let definition = card_by_name(name)
        .unwrap_or_else(|| panic!("unknown card: {name}"))
        .clone();
    let id = state.new_object_id();
    state
        .objects
        .insert(id, CardInstance::new(id, owner, definition));
    id
}

pub fn add_to_hand(state: &mut GameState, name: &str, owner: &str) -> ObjectId {
    let id = new_card(state, owner, name);
    state.player_zones.get_mut(owner).unwrap().hand.insert(id);
    id
}

/// Replaces `owner`'s library with the named cards, so the first name is the
/// first card drawn. Returns the new object ids in the same order.
pub fn stack_library(state: &mut GameState, owner: &str, top_to_bottom: &[&str]) -> Vec<ObjectId> {
    let ids: Vec<ObjectId> = top_to_bottom
        .iter()
        .map(|name| new_card(state, owner, name))
        .collect();
    // The top of the library is the last element.
    state.player_zones.get_mut(owner).unwrap().library = ids.iter().rev().copied().collect();
    ids
}

/// Puts a creature without summoning sickness on the battlefield.
pub fn add_creature(state: &mut GameState, owner: &str, power: i32, toughness: i32) -> ObjectId {
    let definition = CardDefinition {
        name: "Test Creature".into(),
        card_types: vec![CardType::Creature],
        power: Some(power),
        toughness: Some(toughness),
        ..Default::default()
    };
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

/// Puts a permanent on the battlefield that triggers on `trigger`. Count its
/// triggers with `triggers_from` to see which events the game emitted.
pub fn add_watcher(
    state: &mut GameState,
    owner: &str,
    trigger: TriggerEvent,
    filters: Vec<TriggerFilter>,
) -> ObjectId {
    let definition = watcher_definition(ZoneType::Battlefield, trigger, filters);
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

/// A card whose one ability functions in `zone` and triggers on `trigger`.
pub fn watcher_definition(
    zone: ZoneType,
    trigger: TriggerEvent,
    filters: Vec<TriggerFilter>,
) -> CardDefinition {
    let ability = TriggeredAbility {
        trigger,
        filters,
        effect: Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: WATCHER_DESCRIPTION.into(),
    };
    CardDefinition {
        name: "Watcher".into(),
        card_types: vec![CardType::Enchantment],
        abilities: Abilities {
            triggered: HashMap::from([(zone, vec![ability])]),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Puts an enchantment on the battlefield with "If a card would be put into
/// `watched`, put it into `instead` instead." Two of them that watch the same
/// zone and name different zones make the affected player choose (CR 616.1).
pub fn add_redirect(
    state: &mut GameState,
    owner: &str,
    watched: ZoneType,
    instead: ZoneType,
) -> ObjectId {
    let ability = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone { zone: watched },
        filters: vec![],
        modification: EventModification::RedirectToZone(instead),
        is_self_replacement: false,
    };
    let definition = CardDefinition {
        name: "Redirect".into(),
        card_types: vec![CardType::Enchantment],
        abilities: Abilities {
            static_abilities: HashMap::from([(ZoneType::Battlefield, vec![ability])]),
            ..Default::default()
        },
        ..Default::default()
    };
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

/// Creates an object that is in no zone yet.
pub fn add_object(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = state.new_object_id();
    let mut card = CardInstance::new(id, owner, definition);
    card.summoning_sick = false;
    state.objects.insert(id, card);
    id
}

pub fn triggers_from(state: &GameState, source_id: ObjectId) -> usize {
    state
        .pending_triggers
        .iter()
        .filter(|trigger| trigger.source_id == source_id)
        .count()
}
