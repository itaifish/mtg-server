use crate::game::card::ObjectId;
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::{AttackTarget, GameState};

const YOU: &str = "the player";
const OPPONENT: &str = "an opponent";
const NO_OBJECT: &str = "an id that no object has";
const TRIGGERED_ABILITY: &str = "a triggered ability on the stack";
const ACTIVATED_ABILITY: &str = "an activated ability on the stack";
const NOT_IN_THE_GAME: &str = "a player who is not in the game";

fn side(player: &str, other: &str) -> &'static str {
    if player == other {
        YOU
    } else {
        OPPONENT
    }
}

pub(super) fn card_name(state: &GameState, object_id: ObjectId) -> String {
    state
        .objects
        .get(&object_id)
        .map(|card| card.definition.name.clone())
        .unwrap_or_else(|| NO_OBJECT.to_string())
}

/// The object as `player` sees it: its name, its zone, and whose it is.
pub(super) fn of_object(state: &GameState, player: &str, object_id: ObjectId) -> String {
    if let Some(card) = state.objects.get(&object_id) {
        let zone = state
            .find_zone(object_id)
            .map(|(zone, _)| format!("{zone:?}"))
            .unwrap_or_default();
        let holder = if state.battlefield.contains(&object_id) {
            card.controller()
        } else {
            &card.owner
        };
        return format!(
            "{} ({zone}, {})",
            card.definition.name,
            side(player, holder)
        );
    }
    match state.stack.entry(object_id).map(|entry| &entry.kind) {
        Some(StackEntryKind::Ability {
            triggered: true, ..
        }) => TRIGGERED_ABILITY.to_string(),
        Some(_) => ACTIVATED_ABILITY.to_string(),
        None => NO_OBJECT.to_string(),
    }
}

fn of_player(state: &GameState, player: &str, other: &str) -> String {
    if state.living_turn_order.iter().any(|living| living == other) {
        side(player, other).to_string()
    } else {
        NOT_IN_THE_GAME.to_string()
    }
}

pub(super) fn of_target(state: &GameState, player: &str, target: &SpellTarget) -> String {
    match target {
        SpellTarget::Player(other) => of_player(state, player, other),
        SpellTarget::Object(object_id) => of_object(state, player, *object_id),
    }
}

pub(super) fn of_attack_target(state: &GameState, player: &str, target: &AttackTarget) -> String {
    match target {
        AttackTarget::Player(other) => of_player(state, player, other),
        AttackTarget::Planeswalker(object_id) => {
            format!("the planeswalker {}", of_object(state, player, *object_id))
        }
        AttackTarget::Battle(object_id) => {
            format!("the battle {}", of_object(state, player, *object_id))
        }
    }
}
